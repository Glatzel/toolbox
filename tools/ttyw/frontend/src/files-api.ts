export type PathType = "Dir" | "File" | "SymlinkDir" | "SymlinkFile";

export interface FileEntry {
  name: string;
  path: string;
  pathType: PathType;
  size: number;
  mtime: number;
  mime: string;
}

export interface DirectoryListing {
  path: string;
  readonly: boolean;
  entries: FileEntry[];
}

export interface SearchResult {
  query: string;
  basePath: string;
  truncated: boolean;
  entries: FileEntry[];
}

const CHUNK_SIZE = 4 * 1024 * 1024;

export function encodeFilePath(relPath: string): string {
  const cleaned = relPath.replace(/^\/+|\/+$/g, "");
  if (!cleaned) return "";
  return cleaned
    .split("/")
    .filter((s) => s.length > 0)
    .map((seg) => encodeURIComponent(seg))
    .join("/");
}

function apiUrl(relPath: string, suffix = ""): string {
  const enc = encodeFilePath(relPath);
  const base = enc ? `/api/files/${enc}` : "/api/files";
  return `${base}${suffix}`;
}

export function rawFileUrl(relPath: string): string {
  return apiUrl(relPath);
}

export function downloadFileUrl(relPath: string): string {
  return apiUrl(relPath, "?download=1");
}

export function zipDirectoryUrl(relPath: string): string {
  return apiUrl(relPath, "?zip");
}

export async function listDirectory(
  relPath: string,
): Promise<DirectoryListing> {
  const res = await fetch(apiUrl(relPath, "?json"), {
    credentials: "same-origin",
  });
  if (!res.ok) {
    throw new Error(`Failed to list directory (${res.status})`);
  }
  return (await res.json()) as DirectoryListing;
}

export async function searchFiles(
  relPath: string,
  query: string,
): Promise<SearchResult> {
  const res = await fetch(
    apiUrl(relPath, `?q=${encodeURIComponent(query)}&json`),
    { credentials: "same-origin" },
  );
  if (!res.ok) {
    throw new Error(`Search failed (${res.status})`);
  }
  return (await res.json()) as SearchResult;
}

export async function downloadSelectedZip(
  baseDir: string,
  paths: string[],
): Promise<void> {
  const res = await fetch(apiUrl(baseDir, "?zip"), {
    method: "POST",
    credentials: "same-origin",
    headers: { "Content-Type": "application/json" },
    body: JSON.stringify({ paths }),
  });
  if (!res.ok) {
    throw new Error(`ZIP download failed (${res.status})`);
  }
  const blob = await res.blob();
  const url = URL.createObjectURL(blob);
  const a = document.createElement("a");
  a.href = url;
  a.download = "selected.zip";
  document.body.appendChild(a);
  a.click();
  a.remove();
  URL.revokeObjectURL(url);
}

export async function fetchFileHash(relPath: string): Promise<string> {
  const res = await fetch(apiUrl(relPath, "?hash"), {
    credentials: "same-origin",
  });
  if (!res.ok) {
    throw new Error(`Hash failed (${res.status})`);
  }
  return (await res.text()).trim();
}

export async function fetchTextContent(relPath: string): Promise<string> {
  const res = await fetch(apiUrl(relPath), { credentials: "same-origin" });
  if (!res.ok) {
    throw new Error(`Failed to read file (${res.status})`);
  }
  return await res.text();
}

export async function saveTextContent(
  relPath: string,
  content: string,
): Promise<void> {
  const res = await fetch(apiUrl(relPath), {
    method: "PUT",
    credentials: "same-origin",
    body: content,
  });
  if (!res.ok) {
    throw new Error(`Failed to save file (${res.status})`);
  }
}

export async function createDirectory(relPath: string): Promise<void> {
  const res = await fetch(apiUrl(relPath), {
    method: "MKCOL",
    credentials: "same-origin",
  });
  if (!res.ok) {
    throw new Error(`Failed to create folder (${res.status})`);
  }
}

export async function deletePath(relPath: string): Promise<void> {
  const res = await fetch(apiUrl(relPath), {
    method: "DELETE",
    credentials: "same-origin",
  });
  if (!res.ok) {
    throw new Error(`Failed to delete (${res.status})`);
  }
}

export async function deleteBatch(
  baseDir: string,
  paths: string[],
): Promise<void> {
  const res = await fetch(apiUrl(baseDir, "?action=delete-batch"), {
    method: "POST",
    credentials: "same-origin",
    headers: { "Content-Type": "application/json" },
    body: JSON.stringify({ paths }),
  });
  if (!res.ok) {
    throw new Error(`Batch delete failed (${res.status})`);
  }
}

export async function movePath(
  srcRelPath: string,
  dstRelPath: string,
): Promise<void> {
  const res = await fetch(apiUrl(srcRelPath, "?action=move"), {
    method: "POST",
    credentials: "same-origin",
    headers: { "Content-Type": "application/json" },
    body: JSON.stringify({ destination: dstRelPath, overwrite: true }),
  });
  if (!res.ok) {
    throw new Error(`Move failed (${res.status})`);
  }
}

export async function copyPath(
  srcRelPath: string,
  dstRelPath: string,
): Promise<void> {
  const res = await fetch(apiUrl(srcRelPath, "?action=copy"), {
    method: "POST",
    credentials: "same-origin",
    headers: { "Content-Type": "application/json" },
    body: JSON.stringify({ destination: dstRelPath, overwrite: true }),
  });
  if (!res.ok) {
    throw new Error(`Copy failed (${res.status})`);
  }
}

function xhrUpload(
  method: "PUT" | "PATCH",
  url: string,
  body: Blob,
  extraHeaders: Record<string, string>,
  onProgress: (loaded: number) => void,
  signal: AbortSignal,
): Promise<void> {
  return new Promise((resolve, reject) => {
    if (signal.aborted) {
      reject(new DOMException("Aborted", "AbortError"));
      return;
    }
    const xhr = new XMLHttpRequest();
    xhr.open(method, url);
    xhr.withCredentials = true;
    for (const [k, v] of Object.entries(extraHeaders)) {
      xhr.setRequestHeader(k, v);
    }

    const onAbort = () => xhr.abort();
    signal.addEventListener("abort", onAbort, { once: true });

    xhr.upload.onprogress = (ev) => {
      if (ev.lengthComputable) {
        onProgress(ev.loaded);
      }
    };
    xhr.onload = () => {
      signal.removeEventListener("abort", onAbort);
      if (xhr.status >= 200 && xhr.status < 300) {
        onProgress(body.size);
        resolve();
      } else {
        reject(new Error(`Upload failed (${xhr.status})`));
      }
    };
    xhr.onerror = () => {
      signal.removeEventListener("abort", onAbort);
      reject(new Error("Network error during upload"));
    };
    xhr.onabort = () => {
      signal.removeEventListener("abort", onAbort);
      reject(new DOMException("Aborted", "AbortError"));
    };
    xhr.send(body);
  });
}

export async function uploadFileResumable(
  relPath: string,
  file: File,
  onProgress: (loaded: number, total: number) => void,
  signal: AbortSignal,
): Promise<void> {
  const url = apiUrl(relPath);
  const total = file.size;

  if (total <= CHUNK_SIZE) {
    await xhrUpload(
      "PUT",
      url,
      file,
      {},
      (loaded) => onProgress(loaded, total),
      signal,
    );
    return;
  }

  let offset = 0;
  while (offset < total) {
    if (signal.aborted) {
      throw new DOMException("Aborted", "AbortError");
    }
    const end = Math.min(total, offset + CHUNK_SIZE);
    const slice = file.slice(offset, end);
    const baseOffset = offset;
    if (offset === 0) {
      await xhrUpload(
        "PUT",
        url,
        slice,
        {},
        (loaded) => onProgress(baseOffset + loaded, total),
        signal,
      );
    } else {
      await xhrUpload(
        "PATCH",
        url,
        slice,
        { "X-Update-Range": `bytes=${offset}-` },
        (loaded) => onProgress(baseOffset + loaded, total),
        signal,
      );
    }
    offset = end;
  }
}
