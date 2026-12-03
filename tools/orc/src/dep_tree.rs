use std::cell::RefCell;
use std::collections::HashMap;
use std::fs::read_link;
use std::path::{Path, PathBuf};
use std::rc::Rc;
use std::sync::Arc;
use std::{env, fs};

use arbor::protocol::{ILazyTree, ITreeContent};
#[cfg(target_os = "linux")]
use goblin::elf::Elf;
#[cfg(target_os = "windows")]
use goblin::pe::PE;
use owo_colors::OwoColorize;

use crate::cli::ShowOption;

/// Parsed information extracted from a binary on disk.
pub(crate) struct BinaryInfo {
    /// Deduplicated, sorted list of imported library names.
    imports: Vec<String>,
    #[cfg(target_os = "linux")]
    rpaths: Vec<String>,
    #[cfg(target_os = "linux")]
    runpaths: Vec<String>,
}

#[derive(Clone)]
enum BinaryLoad {
    Loaded(Arc<BinaryInfo>),
    Unreadable,
    InvalidFormat,
}

type ResolvedImport = (Option<PathBuf>, Option<PathBuf>);

#[derive(Hash, PartialEq, Eq)]
struct ResolveKey {
    base: PathBuf,
    dll: String,
    #[cfg(target_os = "linux")]
    search_paths: Vec<String>,
}

struct AncestorNode {
    path: PathBuf,
    parent: Option<Rc<AncestorNode>>,
}

impl AncestorNode {
    fn contains(mut node: Option<&Rc<Self>>, target: &Path) -> bool {
        while let Some(cur) = node {
            if cur.path == target {
                return true;
            }
            node = cur.parent.as_ref();
        }
        false
    }

    fn push(parent: Option<Rc<Self>>, path: PathBuf) -> Rc<Self> {
        Rc::new(Self { path, parent })
    }
}

/// Shared configuration and caches for a single dependency scan.
pub struct ScanContext {
    limit: usize,
    show_option: ShowOption,
    env_paths: Vec<PathBuf>,
    binary_cache: RefCell<HashMap<PathBuf, BinaryLoad>>,
    canonical_cache: RefCell<HashMap<PathBuf, PathBuf>>,
    resolve_cache: RefCell<HashMap<ResolveKey, ResolvedImport>>,
    missing_cache: RefCell<HashMap<(PathBuf, usize), bool>>,
}

impl ScanContext {
    pub fn new(limit: usize, show_option: ShowOption) -> Self {
        #[cfg(target_os = "windows")]
        let env_var = "PATH";
        #[cfg(target_os = "linux")]
        let env_var = "LD_LIBRARY_PATH";

        let env_paths = env::var_os(env_var)
            .map(|v| env::split_paths(&v).collect())
            .unwrap_or_default();

        Self::with_env_paths(limit, show_option, env_paths)
    }

    pub fn with_env_paths(limit: usize, show_option: ShowOption, env_paths: Vec<PathBuf>) -> Self {
        Self {
            limit,
            show_option,
            env_paths,
            binary_cache: RefCell::new(HashMap::new()),
            canonical_cache: RefCell::new(HashMap::new()),
            resolve_cache: RefCell::new(HashMap::new()),
            missing_cache: RefCell::new(HashMap::new()),
        }
    }

    fn exceeds_limit(&self, depth: usize, extra: usize) -> bool {
        self.limit > 0 && depth.saturating_add(extra) > self.limit
    }

    fn canonicalize_cached(&self, path: &Path) -> PathBuf {
        if let Some(cached) = self.canonical_cache.borrow().get(path) {
            return cached.clone();
        }
        let canon = fs::canonicalize(path).unwrap_or_else(|_| path.to_path_buf());
        self.canonical_cache
            .borrow_mut()
            .insert(path.to_path_buf(), canon.clone());
        canon
    }

    fn load_binary_info(&self, path: &Path) -> BinaryLoad {
        if let Some(cached) = self.binary_cache.borrow().get(path) {
            return cached.clone();
        }

        let loaded = match fs::read(path) {
            Ok(buf) => match parse_binary_buf(&buf) {
                Some(info) => BinaryLoad::Loaded(Arc::new(info)),
                None => BinaryLoad::InvalidFormat,
            },
            Err(e) => {
                clerk::warn!("Failed to read {}: {}", path.display(), e);
                BinaryLoad::Unreadable
            }
        };

        self.binary_cache
            .borrow_mut()
            .insert(path.to_path_buf(), loaded.clone());
        loaded
    }

    #[cfg(target_os = "windows")]
    fn find_dll_base(&self, name: &str, base: &Path) -> Option<PathBuf> {
        if base.join(name).exists() {
            return Some(base.to_path_buf());
        }
        for p in &self.env_paths {
            if p.join(name).exists() {
                return Some(p.clone());
            }
        }
        None
    }

    #[cfg(target_os = "linux")]
    fn find_dll_base(
        &self,
        name: &str,
        base: &Path,
        rpaths: &[String],
        runpaths: &[String],
    ) -> Option<PathBuf> {
        if base.join(name).exists() {
            return Some(base.to_path_buf());
        }

        for p in &self.env_paths {
            if p.join(name).exists() {
                return Some(p.clone());
            }
        }

        // runpaths take priority over rpaths when present
        let rpath_list = if runpaths.is_empty() {
            rpaths
        } else {
            runpaths
        };
        for raw in rpath_list {
            for entry in raw.split(':').filter(|s| !s.is_empty()) {
                let expanded = expand_origin(entry, base);
                if expanded.join(name).exists() {
                    return Some(expanded);
                }
            }
        }

        #[cfg(not(feature = "test-mode"))]
        {
            const SYSTEM_PATHS: &[&str] = &[
                "/lib",
                "/lib64",
                "/usr/lib",
                "/usr/lib64",
                "/usr/local/lib",
                "/usr/local/lib64",
                #[cfg(target_arch = "x86_64")]
                "/lib/x86_64-linux-gnu",
                #[cfg(target_arch = "x86_64")]
                "/usr/lib/x86_64-linux-gnu",
                #[cfg(target_arch = "aarch64")]
                "/lib/aarch64-linux-gnu",
                #[cfg(target_arch = "aarch64")]
                "/usr/lib/aarch64-linux-gnu",
            ];
            for p in SYSTEM_PATHS {
                let path = Path::new(p);
                if path.join(name).exists() {
                    return Some(path.to_path_buf());
                }
            }
        }

        None
    }

    fn resolve_import(
        &self,
        dll: &str,
        base: &Path,
        #[cfg(target_os = "linux")] info: &BinaryInfo,
    ) -> (Option<PathBuf>, Option<PathBuf>) {
        #[cfg(target_os = "linux")]
        let search_paths = if info.runpaths.is_empty() {
            info.rpaths.clone()
        } else {
            info.runpaths.clone()
        };

        let key = ResolveKey {
            base: base.to_path_buf(),
            dll: dll.to_string(),
            #[cfg(target_os = "linux")]
            search_paths,
        };

        if let Some(cached) = self.resolve_cache.borrow().get(&key) {
            return cached.clone();
        }

        #[cfg(target_os = "windows")]
        let dll_base = self.find_dll_base(dll, base);
        #[cfg(target_os = "linux")]
        let dll_base = self.find_dll_base(dll, base, &info.rpaths, &info.runpaths);

        let link_path = dll_base.as_deref().unwrap_or(base).join(dll);
        let target = DepTree::find_link_target(&link_path);
        let resolved = (dll_base, target);

        self.resolve_cache
            .borrow_mut()
            .insert(key, resolved.clone());
        resolved
    }

    fn has_missing_within(
        &self,
        binary_path: &Path,
        binary_base: &Path,
        current_depth: usize,
        ancestors: &Option<Rc<AncestorNode>>,
    ) -> (bool, bool) {
        if self.exceeds_limit(current_depth, 1) {
            return (false, false);
        }

        let canon = self.canonicalize_cached(binary_path);
        if AncestorNode::contains(ancestors.as_ref(), &canon) {
            return (false, true);
        }

        let remaining = if self.limit == 0 {
            usize::MAX
        } else {
            self.limit.saturating_sub(current_depth)
        };

        if let Some(&cached) = self.missing_cache.borrow().get(&(canon.clone(), remaining)) {
            return (cached, false);
        }

        let info = match self.load_binary_info(binary_path) {
            BinaryLoad::Loaded(info) => info,
            BinaryLoad::Unreadable => return (true, false),
            BinaryLoad::InvalidFormat => return (false, false),
        };

        if info.imports.is_empty() {
            return (false, false);
        }

        let next_ancestors = Some(AncestorNode::push(ancestors.clone(), canon.clone()));
        let mut any_cycle = false;

        for dll in &info.imports {
            #[cfg(target_os = "windows")]
            if is_virtual_import_name(dll) {
                continue;
            }

            let (dll_base, _) = self.resolve_import(
                dll,
                binary_base,
                #[cfg(target_os = "linux")]
                &info,
            );

            let Some(dll_base) = dll_base else {
                self.missing_cache
                    .borrow_mut()
                    .insert((canon, remaining), true);
                return (true, false);
            };

            if remaining > 1 {
                let (child_missing, child_cycle) = self.has_missing_within(
                    &dll_base.join(dll),
                    &dll_base,
                    current_depth + 1,
                    &next_ancestors,
                );
                if child_missing {
                    self.missing_cache
                        .borrow_mut()
                        .insert((canon, remaining), true);
                    return (true, false);
                }
                any_cycle |= child_cycle;
            }
        }

        if !any_cycle {
            self.missing_cache
                .borrow_mut()
                .insert((canon, remaining), false);
        }

        (false, any_cycle)
    }
}

#[cfg(any(target_os = "linux", test))]
fn expand_origin(entry: &str, base: &Path) -> PathBuf {
    let base_str = base.to_string_lossy();
    let expanded = entry
        .replace("${ORIGIN}", &base_str)
        .replace("$ORIGIN", &base_str);
    PathBuf::from(expanded)
}

#[cfg(any(target_os = "windows", test))]
fn is_virtual_import_name(name: &str) -> bool {
    name.get(..10)
        .is_some_and(|prefix| prefix.eq_ignore_ascii_case("api-ms-win"))
}

/// Parse an already-read buffer into a `BinaryInfo`, or return `None` on error.
fn parse_binary_buf(buf: &[u8]) -> Option<BinaryInfo> {
    #[cfg(target_os = "windows")]
    let binary = PE::parse(buf).ok()?;
    #[cfg(target_os = "linux")]
    let binary = Elf::parse(buf).ok()?;

    #[cfg(target_os = "windows")]
    let mut imports: Vec<String> = binary.imports.iter().map(|i| i.dll.to_string()).collect();
    #[cfg(target_os = "linux")]
    let mut imports: Vec<String> = binary.libraries.iter().map(ToString::to_string).collect();
    imports.sort();
    imports.dedup();

    Some(BinaryInfo {
        imports,
        #[cfg(target_os = "linux")]
        rpaths: binary.rpaths.iter().map(ToString::to_string).collect(),
        #[cfg(target_os = "linux")]
        runpaths: binary.runpaths.iter().map(ToString::to_string).collect(),
    })
}

#[derive(Clone)]
pub struct DepTree {
    pub name: String,
    pub base: Option<PathBuf>,
    pub depth: usize,
    pub target: Option<PathBuf>,
    is_cycle: bool,
    ancestors: Option<Rc<AncestorNode>>,
    ctx: Rc<ScanContext>,
}

impl DepTree {
    pub fn root(
        name: &str,
        base: Option<PathBuf>,
        target: Option<PathBuf>,
        ctx: Rc<ScanContext>,
    ) -> Self {
        let ancestors = base
            .as_ref()
            .map(|b| AncestorNode::push(None, ctx.canonicalize_cached(&b.join(name))));
        Self {
            name: name.to_string(),
            base,
            depth: 0,
            target,
            is_cycle: false,
            ancestors,
            ctx,
        }
    }

    fn child(
        &self,
        name: &str,
        base: Option<PathBuf>,
        target: Option<PathBuf>,
        is_cycle: bool,
        ancestors: Option<Rc<AncestorNode>>,
    ) -> Self {
        Self {
            name: name.to_string(),
            base,
            depth: self.depth + 1,
            target,
            is_cycle,
            ancestors,
            ctx: Rc::clone(&self.ctx),
        }
    }

    pub fn find_link_target(link: &Path) -> Option<PathBuf> {
        match read_link(link) {
            Ok(target) if target.is_absolute() => Some(target),
            Ok(target) => Some(std::path::absolute(link.parent()?).ok()?.join(target)),
            Err(_) => None,
        }
    }

    pub fn content_all(&self) -> String {
        match (self.depth, &self.base, &self.target) {
            (0, _, None) => self.name.clone(),
            (_, Some(p), None) => {
                format!(
                    "{} [{}]",
                    self.name,
                    p.join(&self.name).to_string_lossy().green()
                )
            }
            #[cfg(target_os = "windows")]
            (_, None, None) if is_virtual_import_name(&self.name) => {
                format!("{} [{}]", self.name, "VirtualImport".blue())
            }
            (_, None, None) => self.name.red().to_string(),
            (0, _, Some(target)) | (_, Some(_), Some(target)) => {
                format!("{} -> {}", self.name, target.to_string_lossy().green())
            }
            (_, None, Some(target)) => {
                format!("{} -> {}", self.name, target.to_string_lossy().red())
            }
        }
    }

    pub fn content_missing(&self) -> String {
        match (self.depth, &self.base, &self.target) {
            (0, _, None) | (_, Some(_), None) => self.name.clone(),
            (_, None, None) => self.name.red().to_string(),
            (0, _, Some(target)) | (_, Some(_), Some(target)) => {
                format!("{} -> {}", self.name, target.to_string_lossy())
            }
            (_, None, Some(target)) => {
                format!("{} -> {}", self.name, target.to_string_lossy().red())
            }
        }
    }

    pub fn leaves_all(&self) -> Vec<Self> {
        if self.is_cycle || self.ctx.exceeds_limit(self.depth, 1) {
            return Vec::new();
        }
        let Some(base) = &self.base else {
            return Vec::new();
        };
        let path = base.join(&self.name);

        let BinaryLoad::Loaded(info) = self.ctx.load_binary_info(&path) else {
            return Vec::new();
        };

        info.imports
            .iter()
            .map(|dll| {
                let (dll_base, target) = self.ctx.resolve_import(
                    dll,
                    base,
                    #[cfg(target_os = "linux")]
                    &info,
                );
                let (is_cycle, next_ancestors) = match &dll_base {
                    Some(b) => {
                        let canon = self.ctx.canonicalize_cached(&b.join(dll));
                        let cycle = AncestorNode::contains(self.ancestors.as_ref(), &canon);
                        let next = if cycle {
                            self.ancestors.clone()
                        } else {
                            Some(AncestorNode::push(self.ancestors.clone(), canon))
                        };
                        (cycle, next)
                    }
                    None => (false, self.ancestors.clone()),
                };
                self.child(dll, dll_base, target, is_cycle, next_ancestors)
            })
            .collect()
    }

    pub fn leaves_missing(&self) -> Vec<Self> {
        if self.is_cycle || self.ctx.exceeds_limit(self.depth, 1) {
            return Vec::new();
        }
        let Some(base) = &self.base else {
            return Vec::new();
        };

        let BinaryLoad::Loaded(info) = self.ctx.load_binary_info(&base.join(&self.name)) else {
            return Vec::new();
        };

        let mut leaves = Vec::new();

        for dll in &info.imports {
            #[cfg(target_os = "windows")]
            if is_virtual_import_name(dll) {
                continue;
            }

            let (dll_base, target) = self.ctx.resolve_import(
                dll,
                base,
                #[cfg(target_os = "linux")]
                &info,
            );

            let Some(dll_base) = dll_base else {
                leaves.push(self.child(dll, None, target, false, self.ancestors.clone()));
                continue;
            };

            if self.ctx.exceeds_limit(self.depth, 2) {
                continue;
            }

            let canon = self.ctx.canonicalize_cached(&dll_base.join(dll));
            if AncestorNode::contains(self.ancestors.as_ref(), &canon) {
                continue;
            }

            let (has_missing, _) = self.ctx.has_missing_within(
                &dll_base.join(dll),
                &dll_base,
                self.depth + 1,
                &self.ancestors,
            );

            if has_missing {
                let next_ancestors = Some(AncestorNode::push(self.ancestors.clone(), canon));
                leaves.push(self.child(dll, Some(dll_base), target, false, next_ancestors));
            }
        }
        leaves
    }
}

impl ITreeContent for DepTree {
    fn content(&self) -> impl AsRef<str> {
        match self.ctx.show_option {
            ShowOption::All => self.content_all(),
            ShowOption::Missing => self.content_missing(),
        }
    }
}

impl ILazyTree for DepTree {
    type Leaf = Self;
    type Leaves = std::vec::IntoIter<Self>;

    fn leaves(&self) -> Self::Leaves {
        match self.ctx.show_option {
            ShowOption::All => self.leaves_all().into_iter(),
            ShowOption::Missing => self.leaves_missing().into_iter(),
        }
    }
}

#[cfg(test)]
mod tests {
    use arbor::indents::AsciiIndent;
    use arbor::renders::LazyRender;

    use super::*;

    fn loaded_info(imports: &[&str]) -> BinaryLoad {
        BinaryLoad::Loaded(Arc::new(BinaryInfo {
            imports: imports.iter().map(|s| (*s).to_string()).collect(),
            #[cfg(target_os = "linux")]
            rpaths: Vec::new(),
            #[cfg(target_os = "linux")]
            runpaths: Vec::new(),
        }))
    }

    fn seed_lib(ctx: &ScanContext, dir: &Path, name: &str, imports: &[&str]) {
        let full = dir.join(name);
        ctx.canonical_cache
            .borrow_mut()
            .insert(full.clone(), full.clone());
        ctx.binary_cache
            .borrow_mut()
            .insert(full, loaded_info(imports));
        ctx.resolve_cache.borrow_mut().insert(
            ResolveKey {
                base: dir.to_path_buf(),
                dll: name.to_string(),
                #[cfg(target_os = "linux")]
                search_paths: Vec::new(),
            },
            (Some(dir.to_path_buf()), None),
        );
    }

    fn seed_missing(ctx: &ScanContext, dir: &Path, name: &str) {
        ctx.resolve_cache.borrow_mut().insert(
            ResolveKey {
                base: dir.to_path_buf(),
                dll: name.to_string(),
                #[cfg(target_os = "linux")]
                search_paths: Vec::new(),
            },
            (None, None),
        );
    }

    #[test]
    fn cycle_terminates_at_limit_zero() {
        let dir = PathBuf::from("/virtual");
        let ctx = Rc::new(ScanContext::with_env_paths(0, ShowOption::All, Vec::new()));
        seed_lib(&ctx, &dir, "a.so", &["b.so"]);
        seed_lib(&ctx, &dir, "b.so", &["a.so"]);

        let root = DepTree::root("a.so", Some(dir), None, Rc::clone(&ctx));
        let rendered = LazyRender::new(root, AsciiIndent).to_string();
        assert!(rendered.contains("a.so"));
        assert!(rendered.contains("b.so"));
        assert_eq!(rendered.lines().count(), 3);
    }

    #[test]
    fn diamond_dag_expands_both_branches_without_re_parsing() {
        let dir = PathBuf::from("/virtual");
        let ctx = Rc::new(ScanContext::with_env_paths(0, ShowOption::All, Vec::new()));
        seed_lib(&ctx, &dir, "root.so", &["left.so", "right.so"]);
        seed_lib(&ctx, &dir, "left.so", &["shared.so"]);
        seed_lib(&ctx, &dir, "right.so", &["shared.so"]);
        seed_lib(&ctx, &dir, "shared.so", &[]);

        let root = DepTree::root("root.so", Some(dir), None, Rc::clone(&ctx));
        let rendered = LazyRender::new(root, AsciiIndent).to_string();
        assert_eq!(
            rendered.lines().filter(|l| l.contains("shared.so")).count(),
            2
        );
    }

    #[test]
    fn deep_transitive_missing_respects_limit() {
        let dir = PathBuf::from("/virtual");

        // root -> mid1 -> mid2 -> missing.so (depth 3)
        let ctx_unlimited = Rc::new(ScanContext::with_env_paths(
            0,
            ShowOption::Missing,
            Vec::new(),
        ));
        seed_lib(&ctx_unlimited, &dir, "root.so", &["mid1.so"]);
        seed_lib(&ctx_unlimited, &dir, "mid1.so", &["mid2.so"]);
        seed_lib(&ctx_unlimited, &dir, "mid2.so", &["missing.so"]);
        seed_missing(&ctx_unlimited, &dir, "missing.so");

        let root = DepTree::root("root.so", Some(dir.clone()), None, ctx_unlimited);
        let rendered = LazyRender::new(root, AsciiIndent).to_string();
        assert!(rendered.contains("mid1.so"));
        assert!(rendered.contains("mid2.so"));
        assert!(rendered.contains("missing.so"));

        // With limit=2, depth-3 missing.so is outside the limit, so mid1.so has no missing deps within limit.
        let ctx_limit_2 = Rc::new(ScanContext::with_env_paths(
            2,
            ShowOption::Missing,
            Vec::new(),
        ));
        seed_lib(&ctx_limit_2, &dir, "root.so", &["mid1.so"]);
        seed_lib(&ctx_limit_2, &dir, "mid1.so", &["mid2.so"]);
        seed_lib(&ctx_limit_2, &dir, "mid2.so", &["missing.so"]);
        seed_missing(&ctx_limit_2, &dir, "missing.so");

        let root_2 = DepTree::root("root.so", Some(dir), None, ctx_limit_2);
        let rendered_2 = LazyRender::new(root_2, AsciiIndent).to_string();
        assert_eq!(rendered_2, "root.so\n");
    }

    #[test]
    fn origin_expansion_replaces_both_forms() {
        let base = Path::new("/opt/app/bin");
        assert_eq!(
            expand_origin("$ORIGIN/../lib", base),
            PathBuf::from("/opt/app/bin/../lib")
        );
        assert_eq!(
            expand_origin("${ORIGIN}/lib", base),
            PathBuf::from("/opt/app/bin/lib")
        );
    }

    #[test]
    fn virtual_import_check_is_case_insensitive() {
        assert!(is_virtual_import_name("api-ms-win-crt-runtime-l1-1-0.dll"));
        assert!(is_virtual_import_name("API-MS-WIN-core-heap-l1-1-0.dll"));
        assert!(!is_virtual_import_name("KERNEL32.dll"));
    }
}
