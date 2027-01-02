# Changelog

All notable changes to this project will be documented in this file.

The format is based on [Keep a Changelog](https://keepachangelog.com/en/1.0.0/),
and this project adheres to [Semantic Versioning](https://semver.org/spec/v2.0.0.html).

## [2026.12.1] - 2027-01-02

### Added

- **(mischief)** Add gloss code span crate and mischief-serde plugins by @Glatzel in [#975](https://github.com/Glatzel/toolbox/pull/975)
- **(ttyw)** Add dufs-style file server and enforce .worktree policy by @Glatzel in [#983](https://github.com/Glatzel/toolbox/pull/983)

### Fixed

- **(gloss)** Support targets without atomic pointer operations by @Glatzel in [#993](https://github.com/Glatzel/toolbox/pull/993)

## [2026.12.0] - 2026-12-03

### Added

- Add some notation type by @Glatzel in [#909](https://github.com/Glatzel/toolbox/pull/909)
- **(ttyw)** Add persistent sessions, intranet auth, mobile keys, and startup QR by @Glatzel in [#965](https://github.com/Glatzel/toolbox/pull/965)

### Changed

- **(spek)** Improve impl ISignal by @Glatzel in [#910](https://github.com/Glatzel/toolbox/pull/910)
- Update doc by @Glatzel in [#912](https://github.com/Glatzel/toolbox/pull/912)
- Layer mischief diagnostics and macros by @Glatzel in [#943](https://github.com/Glatzel/toolbox/pull/943)
- **(mischief)** Reduce no_std memory usage and fix crate issues by @Glatzel in [#962](https://github.com/Glatzel/toolbox/pull/962)
- **(arbor,orc)** Optimize rendering and dependency scanning, add tree macros by @Glatzel in [#964](https://github.com/Glatzel/toolbox/pull/964)

### Documentation

- Update rax-nmea doc by @Glatzel in [#913](https://github.com/Glatzel/toolbox/pull/913)

### Fixed

- Fuzz by @Glatzel in [#911](https://github.com/Glatzel/toolbox/pull/911)

### Performance

- **(rax)** Optimize rax and rax-nmea, forbid unsafe code, and improve fuzz tests by @Glatzel in [#963](https://github.com/Glatzel/toolbox/pull/963)

## [2026.10.11] - 2026-10-13

### Added

- **(spek)** Add some fn by @Glatzel in [#884](https://github.com/Glatzel/toolbox/pull/884)
- **(spek)** Add some fn by @Glatzel in [#886](https://github.com/Glatzel/toolbox/pull/886)

### Changed

- **(spek)** Impl frequency_range by @Glatzel in [#885](https://github.com/Glatzel/toolbox/pull/885)
- **(spek)** Restruct crate by @Glatzel in [#887](https://github.com/Glatzel/toolbox/pull/887)
- **(spek)** Modify some types by @Glatzel in [#888](https://github.com/Glatzel/toolbox/pull/888)
- **(spek)** Impl signal by @Glatzel in [#889](https://github.com/Glatzel/toolbox/pull/889)
- Update data_types.rs by @Glatzel in [#896](https://github.com/Glatzel/toolbox/pull/896)

### Performance

- **(spek)** Improve stft perf by @Glatzel in [#895](https://github.com/Glatzel/toolbox/pull/895)

### Refactor

- Only keep phastft by @Glatzel in [#876](https://github.com/Glatzel/toolbox/pull/876)
- Reconstruct spek by @Glatzel in [#883](https://github.com/Glatzel/toolbox/pull/883)

### Removed

- Remove path-slash by @Glatzel in [#874](https://github.com/Glatzel/toolbox/pull/874)
- Remove dunce by @Glatzel in [#875](https://github.com/Glatzel/toolbox/pull/875)

### Testing

- Update conversion.rs by @Glatzel in [#882](https://github.com/Glatzel/toolbox/pull/882)

## [2026.10.5] - 2026-10-05

### Changed

- Spek by @Glatzel in [#783](https://github.com/Glatzel/toolbox/pull/783)
- **(spek)** Use iter api by @Glatzel in [#831](https://github.com/Glatzel/toolbox/pull/831)
- Use iter api to get split complex by @Glatzel in [#842](https://github.com/Glatzel/toolbox/pull/842)
- Improve bench mark to avoid clone effect measurement by @Glatzel in [#843](https://github.com/Glatzel/toolbox/pull/843)

### Fixed

- Fuzz test by @Glatzel in [#826](https://github.com/Glatzel/toolbox/pull/826)
- Spek bench by @Glatzel in [#830](https://github.com/Glatzel/toolbox/pull/830)

### Performance

- **(rax)** Optimize UntilChar by @Glatzel in [#825](https://github.com/Glatzel/toolbox/pull/825)
- Try to improve istft by @Glatzel in [#844](https://github.com/Glatzel/toolbox/pull/844)

### Removed

- Remove clerk in rax by @Glatzel in [#862](https://github.com/Glatzel/toolbox/pull/862)

### Testing

- Add real nmea bench by @Glatzel in [#824](https://github.com/Glatzel/toolbox/pull/824)

## [2026.9.14] - 2026-09-17

### Changed

- **(ttyw)** Change default shell by @Glatzel in [#805](https://github.com/Glatzel/toolbox/pull/805)
- **(rax)** Change api name by @Glatzel in [#812](https://github.com/Glatzel/toolbox/pull/812)
- **(rax)** Change api and rule lifetime by @Glatzel in [#817](https://github.com/Glatzel/toolbox/pull/817)
- Dispatch rule by @Glatzel in [#818](https://github.com/Glatzel/toolbox/pull/818)
- Change parser lifetime by @Glatzel in [#820](https://github.com/Glatzel/toolbox/pull/820)
- **(rax)** Optimize parser by @Glatzel in [#822](https://github.com/Glatzel/toolbox/pull/822)

### Fixed

- **(ttyw)** Input number key by @Glatzel in [#804](https://github.com/Glatzel/toolbox/pull/804)
- Fuzz test by @Glatzel in [#816](https://github.com/Glatzel/toolbox/pull/816)

## [2026.9.10] - 2026-09-09

### Testing

- **(orc)** Avoid renovate update test file by @Glatzel in [#774](https://github.com/Glatzel/toolbox/pull/774)

## [2026.8.22] - 2026-08-22

### Changed

- Migrate chrono to jiff by @Glatzel in [#765](https://github.com/Glatzel/toolbox/pull/765)

### Fixed

- **(kioyu)** Test by @Glatzel in [#762](https://github.com/Glatzel/toolbox/pull/762)

### Revert

- Revert "feat: Delete tools/shook directory" by @Glatzel in [#742](https://github.com/Glatzel/toolbox/pull/742)

### Testing

- **(rax)** Add some test cases by @Glatzel in [#760](https://github.com/Glatzel/toolbox/pull/760)

## [2026.8.4] - 2026-08-08

### Added

- Add hou-variable by @Glatzel in [#719](https://github.com/Glatzel/toolbox/pull/719)

### Changed

- **(clerk)** Simplify macro by @Glatzel in [#695](https://github.com/Glatzel/toolbox/pull/695)
- **(mischief)** More feature control over mischief by @Glatzel in [#696](https://github.com/Glatzel/toolbox/pull/696)
- **(mischief)** Split textwrap feature by @Glatzel in [#705](https://github.com/Glatzel/toolbox/pull/705)
- Get license by @Glatzel in [#716](https://github.com/Glatzel/toolbox/pull/716)
- **(vinaya)** Improve ergonomics by @Glatzel in [#720](https://github.com/Glatzel/toolbox/pull/720)
- **(vinaya)** Improve ergonomics by @Glatzel in [#722](https://github.com/Glatzel/toolbox/pull/722)

### Fixed

- **(mischief)** Backtrace by @Glatzel in [#701](https://github.com/Glatzel/toolbox/pull/701)
- **(mischief)** Color by @Glatzel in [#704](https://github.com/Glatzel/toolbox/pull/704)
- Vinaya sidefx web api by @Glatzel in [#712](https://github.com/Glatzel/toolbox/pull/712)
- Update sidefx.rs by @Glatzel in [#725](https://github.com/Glatzel/toolbox/pull/725)
- **(vinaya)** Update options.rs by @Glatzel in [#727](https://github.com/Glatzel/toolbox/pull/727)

### Testing

- **(vinaya)** Add test by @Glatzel in [#723](https://github.com/Glatzel/toolbox/pull/723)

## [2026.7.27] - 2026-07-29

### Performance

- More compact decoder structure by @Glatzel in [#664](https://github.com/Glatzel/toolbox/pull/664)
- Try improve perf by inline by @Glatzel in [#665](https://github.com/Glatzel/toolbox/pull/665)
- More compact decoder by @Glatzel in [#674](https://github.com/Glatzel/toolbox/pull/674)

### Testing

- **(rax)** Add test cases by @Glatzel in [#667](https://github.com/Glatzel/toolbox/pull/667)

## [2026.7.19] - 2026-07-19

### Added

- **(rax)** Add default for decoder by @Glatzel in [#625](https://github.com/Glatzel/toolbox/pull/625)

### Fixed

- **(rax-nmea)** Gsv subtract with overflow by @Glatzel in [#618](https://github.com/Glatzel/toolbox/pull/618)
- Benchmark.yml by @Glatzel in [#624](https://github.com/Glatzel/toolbox/pull/624)
- Trailing semicolons in expression macro bodies by @Glatzel in [#633](https://github.com/Glatzel/toolbox/pull/633)

### Testing

- **(rax, rax-nmea)** Add fuzz test by @Glatzel in [#613](https://github.com/Glatzel/toolbox/pull/613)
- Add function to fuzz by @Glatzel in [#616](https://github.com/Glatzel/toolbox/pull/616)

## [2026.7.6] - 2026-07-07

### Added

- **(mischief)** Add backtrace by @Glatzel in [#560](https://github.com/Glatzel/toolbox/pull/560)
- **(rax-nmea)** Add some common varient by @Glatzel in [#572](https://github.com/Glatzel/toolbox/pull/572)
- **(mischief)** Add backtrace feature by @Glatzel in [#592](https://github.com/Glatzel/toolbox/pull/592)

### Changed

- **(envoy)** Simplify to_vec_string for `*mut *mut c_char` by @Glatzel in [#576](https://github.com/Glatzel/toolbox/pull/576)
- **(envoy)** Distinguish `to_vec_string` and `to_vec_string_null_terminated` by @Glatzel in [#577](https://github.com/Glatzel/toolbox/pull/577)
- **(vinaya)** Change `check_is_installed` to `installed` by @Glatzel in [#579](https://github.com/Glatzel/toolbox/pull/579)
- **(rax)** Zero-copy decoder by @Glatzel in [#586](https://github.com/Glatzel/toolbox/pull/586)
- Delete tools/shook directory by @Glatzel in [#603](https://github.com/Glatzel/toolbox/pull/603)

### Fixed

- **(mischief)** Report size least 128 bytes by @Glatzel in [#590](https://github.com/Glatzel/toolbox/pull/590)

### Refactor

- Split vinaya to crates by @Glatzel in [#557](https://github.com/Glatzel/toolbox/pull/557)
- **(rax)** Add dispatcher trait to parser by @Glatzel in [#569](https://github.com/Glatzel/toolbox/pull/569)
- **(rax)** Modify rax interface by @Glatzel in [#610](https://github.com/Glatzel/toolbox/pull/610)

### Removed

- **(vinaya)** Remove generate proto cmd by @Glatzel in [#559](https://github.com/Glatzel/toolbox/pull/559)

### Revert

- "feat(mischief): add backtrace" by @Glatzel in [#563](https://github.com/Glatzel/toolbox/pull/563)

### Testing

- **(mischief)** Clean test by @Glatzel in [#564](https://github.com/Glatzel/toolbox/pull/564)
- **(vinaya)** Test static path by @Glatzel in [#573](https://github.com/Glatzel/toolbox/pull/573)
- **(vinaya)** Add test from version by @Glatzel in [#575](https://github.com/Glatzel/toolbox/pull/575)
- **(envoy)** Add test for `to_vec_cstring` by @Glatzel in [#578](https://github.com/Glatzel/toolbox/pull/578)
- **(rax-nmea)** Add some time test by @Glatzel in [#611](https://github.com/Glatzel/toolbox/pull/611)

## [2026.5.29] - 2026-06-01

### Added

- **(envoy)** Add with_capacity by @Glatzel in [#552](https://github.com/Glatzel/toolbox/pull/552)

### Changed

- **(envoy)** VecCString own ptr by @Glatzel in [#543](https://github.com/Glatzel/toolbox/pull/543)
- **(envoy)** Make ptr_buffer lazy by @Glatzel in [#550](https://github.com/Glatzel/toolbox/pull/550)

## [2026.5.18] - 2026-05-18

### Changed

- Change mischief indent color by @Glatzel in [#517](https://github.com/Glatzel/toolbox/pull/517)
- **(python)** Revert to python 3.11 by @Glatzel in [#519](https://github.com/Glatzel/toolbox/pull/519)

## [2026.5.14] - 2026-05-14

### Added

- Add some error message by @Glatzel in [#514](https://github.com/Glatzel/toolbox/pull/514)

## [2026.5.13] - 2026-05-13

### Added

- **(ttyw)** Add padding by @Glatzel in [#502](https://github.com/Glatzel/toolbox/pull/502)
- **(vinaya-cli)** Add error message for generate_proto by @Glatzel in [#511](https://github.com/Glatzel/toolbox/pull/511)

### Changed

- Eliminate Unwrap by @Glatzel in [#510](https://github.com/Glatzel/toolbox/pull/510)

### Fixed

- **(ttyw)** Overlay.ts import by @Glatzel in [#492](https://github.com/Glatzel/toolbox/pull/492)
- **(ttyw)** Multi connection after reconncting by @Glatzel in [#495](https://github.com/Glatzel/toolbox/pull/495)
- **(orc)** Clippy by @Glatzel in [#501](https://github.com/Glatzel/toolbox/pull/501)

## [2026.5.1] - 2026-05-01

### Added

- Add npm package by @Glatzel in [#487](https://github.com/Glatzel/toolbox/pull/487)

### Changed

- **(ttyw)** Set default log level by @Glatzel in [#484](https://github.com/Glatzel/toolbox/pull/484)

### Fixed

- Update index.html by @Glatzel in [#489](https://github.com/Glatzel/toolbox/pull/489)
- **(ttyw)** Embed font by @Glatzel in [#490](https://github.com/Glatzel/toolbox/pull/490)

### Testing

- Add test for lazy tree and clap style by @Glatzel in [#482](https://github.com/Glatzel/toolbox/pull/482)

## [2026.4.30] - 2026-04-30

### Added

- **(ttyw)** Add frontend check by @Glatzel in [#478](https://github.com/Glatzel/toolbox/pull/478)

### Changed

- Kioyu retry by @Glatzel in [#471](https://github.com/Glatzel/toolbox/pull/471)
- Kioyu simplify retry by @Glatzel in [#472](https://github.com/Glatzel/toolbox/pull/472)
- Ttyw by @Glatzel in [#477](https://github.com/Glatzel/toolbox/pull/477)

## [2026.4.16] - 2026-04-16

### Changed

- Kioyu by @Glatzel in [#447](https://github.com/Glatzel/toolbox/pull/447)
- Shook msb by @Glatzel in [#440](https://github.com/Glatzel/toolbox/pull/440)
- Shook add run mode by @Glatzel in [#452](https://github.com/Glatzel/toolbox/pull/452)
- Use kioyu in shook run by @Glatzel in [#456](https://github.com/Glatzel/toolbox/pull/456)

### Fixed

- Update dispatcher.rs by @Glatzel in [#448](https://github.com/Glatzel/toolbox/pull/448)
- Shook options by @Glatzel in [#451](https://github.com/Glatzel/toolbox/pull/451)

### Removed

- Remove useless comment by @Glatzel in [#462](https://github.com/Glatzel/toolbox/pull/462)

### Testing

- Simplify kioyu test by @Glatzel in [#461](https://github.com/Glatzel/toolbox/pull/461)

## [2026.4.7] - 2026-04-07

### Changed

- Shook by @Glatzel in [#435](https://github.com/Glatzel/toolbox/pull/435)

### Fixed

- Log level filter by @Glatzel in [#443](https://github.com/Glatzel/toolbox/pull/443)

### Refactor

- Clerk by @Glatzel in [#441](https://github.com/Glatzel/toolbox/pull/441)

## [2026.4.3] - 2026-04-03

### Added

- Support Orc linux by @Glatzel in [#413](https://github.com/Glatzel/toolbox/pull/413)

### Changed

- Orc by @Glatzel in [#405](https://github.com/Glatzel/toolbox/pull/405)
- Create README.md by @Glatzel in [#418](https://github.com/Glatzel/toolbox/pull/418)
- Lazy tree by @Glatzel in [#426](https://github.com/Glatzel/toolbox/pull/426)

### Fixed

- No rust doc test by @Glatzel in [#391](https://github.com/Glatzel/toolbox/pull/391)

### Refactor

- Orc by @Glatzel in [#408](https://github.com/Glatzel/toolbox/pull/408)
- Update cli.rs by @Glatzel in [#409](https://github.com/Glatzel/toolbox/pull/409)
- Platform specified tree by @Glatzel in [#411](https://github.com/Glatzel/toolbox/pull/411)
- Simplify tree impl by @Glatzel in [#424](https://github.com/Glatzel/toolbox/pull/424)
- Remove clone in ITree by @Glatzel in [#425](https://github.com/Glatzel/toolbox/pull/425)
- Simplify orc by claude by @Glatzel in [#429](https://github.com/Glatzel/toolbox/pull/429)

### Removed

- Remove draft.rs by @Glatzel in [#407](https://github.com/Glatzel/toolbox/pull/407)

### Testing

- Vinaya test by @Glatzel in [#392](https://github.com/Glatzel/toolbox/pull/392)

## [2026.3.17] - 2026-03-17

### Added

- Add vinaya by @Glatzel in [#386](https://github.com/Glatzel/toolbox/pull/386)

### Changed

- Init tools folder by @Glatzel in [#363](https://github.com/Glatzel/toolbox/pull/363)

### Documentation

- Add examples by @Glatzel in [#382](https://github.com/Glatzel/toolbox/pull/382)

### Removed

- Remove README.md by @Glatzel in [#376](https://github.com/Glatzel/toolbox/pull/376)

## [2026.3.14] - 2026-03-14

### Changed

- Use community macro to generate read-only struct by @Glatzel in [#350](https://github.com/Glatzel/toolbox/pull/350)
- Arbor by @Glatzel in [#362](https://github.com/Glatzel/toolbox/pull/362)
- "ci: Update ci.yml" by @Glatzel in [#366](https://github.com/Glatzel/toolbox/pull/366)

### Documentation

- Add arbor and mischief doc by @Glatzel in [#370](https://github.com/Glatzel/toolbox/pull/370)

### Refactor

- Mischief by @Glatzel in [#368](https://github.com/Glatzel/toolbox/pull/368)

## [0.0.38] - 2026-02-24

### Changed

- Use insta test by @Glatzel in [#338](https://github.com/Glatzel/toolbox/pull/338)
- Mischief auto fancy by @Glatzel in [#340](https://github.com/Glatzel/toolbox/pull/340)
- Distinguish to_string and to_string_lossy by @Glatzel in [#345](https://github.com/Glatzel/toolbox/pull/345)

### Revert

- Add fancy feature back by @Glatzel in [#348](https://github.com/Glatzel/toolbox/pull/348)

## [0.0.37] - 2026-01-22

### Fixed

- Deal with invalid utf8 c string to string by @Glatzel in [#328](https://github.com/Glatzel/toolbox/pull/328)

### Refactor

- Use result instead of option by @Glatzel in [#326](https://github.com/Glatzel/toolbox/pull/326)
- Error handling by @Glatzel in [#327](https://github.com/Glatzel/toolbox/pull/327)

## [0.0.36] - 2026-01-21

### Fixed

- Null pointer by @Glatzel in [#324](https://github.com/Glatzel/toolbox/pull/324)

## [0.0.35] - 2026-01-21

### Changed

- Envoy as str by @Glatzel in [#322](https://github.com/Glatzel/toolbox/pull/322)

## [0.0.34] - 2026-01-20

### Changed

- Release conda package in demon-forge by @Glatzel in [#314](https://github.com/Glatzel/toolbox/pull/314)

### Refactor

- C string handing in envoy by @Glatzel in [#319](https://github.com/Glatzel/toolbox/pull/319)

## [0.0.33] - 2025-12-27

### Fixed

- Release ci by @Glatzel in [#310](https://github.com/Glatzel/toolbox/pull/310)

### Revert

- Add vscode settings by @Glatzel in [#305](https://github.com/Glatzel/toolbox/pull/305)

## [0.0.32] - 2025-10-15

### Added

- Add compile error on both defmt and tracing enabled by @Glatzel in [#254](https://github.com/Glatzel/toolbox/pull/254)
- Add trait to derive by @Glatzel in [#263](https://github.com/Glatzel/toolbox/pull/263)

### Fixed

- Changelog ci by @Glatzel in [#269](https://github.com/Glatzel/toolbox/pull/269)

### Removed

- Remove useless ref param by @Glatzel in [#264](https://github.com/Glatzel/toolbox/pull/264)

## [0.0.31] - 2025-10-05

### Added

- Add readme by @Glatzel in [#239](https://github.com/Glatzel/toolbox/pull/239)
- Add defmt log by @Glatzel in [#246](https://github.com/Glatzel/toolbox/pull/246)

### Removed

- Remove useless features by @Glatzel in [#244](https://github.com/Glatzel/toolbox/pull/244)

## [0.0.30] - 2025-09-10

### Changed

- Impl display for report by @Glatzel in [#232](https://github.com/Glatzel/toolbox/pull/232)

## [0.0.29] - 2025-09-09

### Changed

- New terminal error render for mischief by @Glatzel in [#221](https://github.com/Glatzel/toolbox/pull/221)
- Use standard error for library by @Glatzel in [#224](https://github.com/Glatzel/toolbox/pull/224)
- Use hashbrown instead of std hashmap by @Glatzel in [#225](https://github.com/Glatzel/toolbox/pull/225)

### Documentation

- Add docs for rust crates by @Glatzel in [#226](https://github.com/Glatzel/toolbox/pull/226)

### Fixed

- No std rax by @Glatzel in [#223](https://github.com/Glatzel/toolbox/pull/223)

## [0.0.28] - 2025-09-06

### Added

- Add other fields to mischief protocol like miette by @Glatzel in [#213](https://github.com/Glatzel/toolbox/pull/213)

### Changed

- Use mischief instead of miette by @Glatzel in [#214](https://github.com/Glatzel/toolbox/pull/214)

### Fixed

- Mischief long line length by @Glatzel in [#216](https://github.com/Glatzel/toolbox/pull/216)

## [0.0.27] - 2025-09-04

### Performance

- Use vec to store error message by @Glatzel in [#205](https://github.com/Glatzel/toolbox/pull/205)

### Refactor

- New framework for mischief by @Glatzel in [#209](https://github.com/Glatzel/toolbox/pull/209)

### Removed

- Remove unused features by @Glatzel in [#211](https://github.com/Glatzel/toolbox/pull/211)

### Testing

- Add mischief test by @Glatzel in [#202](https://github.com/Glatzel/toolbox/pull/202)

## [0.0.26] - 2025-08-30

### Changed

- Mischief by @Glatzel in [#200](https://github.com/Glatzel/toolbox/pull/200)

### Refactor

- Clerk by @Glatzel in [#198](https://github.com/Glatzel/toolbox/pull/198)

## [0.0.25] - 2025-07-26

### Added

- Add arm64 test by @Glatzel in [#169](https://github.com/Glatzel/toolbox/pull/169)
- Add rax by @Glatzel in [#171](https://github.com/Glatzel/toolbox/pull/171)

## [0.0.24] - 2025-07-20

### Changed

- Use cchar by @Glatzel in [#167](https://github.com/Glatzel/toolbox/pull/167)

## [0.0.23] - 2025-07-18

### Added

- Add serde for loglevel by @Glatzel in [#162](https://github.com/Glatzel/toolbox/pull/162)

### Removed

- Remove re-export by @Glatzel in [#154](https://github.com/Glatzel/toolbox/pull/154)

### Revert

- "feat: remove re-export" by @Glatzel in [#156](https://github.com/Glatzel/toolbox/pull/156)

## [0.0.22] - 2025-07-09

### Fixed

- Add null fn by @Glatzel in [#152](https://github.com/Glatzel/toolbox/pull/152)

## [0.0.21] - 2025-07-03

### Added

- Add fast init log by @Glatzel in [#147](https://github.com/Glatzel/toolbox/pull/147)

## [0.0.20] - 2025-06-06

### Fixed

- Envoy by @Glatzel in [#134](https://github.com/Glatzel/toolbox/pull/134)

## [0.0.19] - 2025-06-05

### Fixed

- ToVecCStr by @Glatzel in [#129](https://github.com/Glatzel/toolbox/pull/129)

## [0.0.18] - 2025-06-05

### Fixed

- Add test back by @Glatzel in [#123](https://github.com/Glatzel/toolbox/pull/123)
- Correct name by @Glatzel in [#126](https://github.com/Glatzel/toolbox/pull/126)

## [0.0.17] - 2025-06-04

### Changed

- New tools by @Glatzel in [#119](https://github.com/Glatzel/toolbox/pull/119)

## [0.0.16] - 2025-06-03

### Added

- Add support for *const *const i8 by @Glatzel in [#116](https://github.com/Glatzel/toolbox/pull/116)

## [0.0.15] - 2025-06-01

### Fixed

- CStrToString for *mut i8 and [i8] by @Glatzel in [#110](https://github.com/Glatzel/toolbox/pull/110)

## [0.0.14] - 2025-06-01

### Added

- Add more cstr tools by @Glatzel in [#108](https://github.com/Glatzel/toolbox/pull/108)

## [0.0.13] - 2025-05-31

### Changed

- Impl PtrToString for *mut i8 by @Glatzel in [#104](https://github.com/Glatzel/toolbox/pull/104)

## [0.0.12] - 2025-05-31

### Fixed

- Pre commit by @Glatzel in [#100](https://github.com/Glatzel/toolbox/pull/100)

## [0.0.10] - 2025-05-12

### Fixed

- **(rust)** Null macro by @Glatzel in [#74](https://github.com/Glatzel/toolbox/pull/74)

## [0.0.9] - 2025-04-21

### Added

- Initial renovate bot by @Glatzel in [#39](https://github.com/Glatzel/toolbox/pull/39)

## [0.0.8] - 2025-04-11

### Added

- Add level filter back by @Glatzel in [#34](https://github.com/Glatzel/toolbox/pull/34)

## [0.0.7] - 2025-04-11

### Added

- Add color option to terminal layer by @Glatzel in [#31](https://github.com/Glatzel/toolbox/pull/31)

## [0.0.6] - 2025-04-11

### Removed

- Remove log level setting in layer by @Glatzel in [#29](https://github.com/Glatzel/toolbox/pull/29)

## [0.0.5] - 2025-03-26

### Changed

- Python by @Glatzel in [#19](https://github.com/Glatzel/toolbox/pull/19)

## [0.0.4] - 2025-03-09

### Added

- Add macro to wrap tracing macro by @Glatzel in [#16](https://github.com/Glatzel/toolbox/pull/16)

## [0.0.2] - 2025-02-14

### Added

- Add changelog by @Glatzel in [#8](https://github.com/Glatzel/toolbox/pull/8)
- Add vscode setting and markdown lint config by @Glatzel in [#9](https://github.com/Glatzel/toolbox/pull/9)

### Changed

- File layer by @Glatzel in [#7](https://github.com/Glatzel/toolbox/pull/7)
- Deal with some writting cases in file layer by @Glatzel in [#10](https://github.com/Glatzel/toolbox/pull/10)
- Simplify terminal layer fn by @Glatzel in [#11](https://github.com/Glatzel/toolbox/pull/11)

### Documentation

- Add sample to `terminal_layer` by @Glatzel in [#2](https://github.com/Glatzel/toolbox/pull/2)

### Performance

- Use static styled string by @Glatzel in [#6](https://github.com/Glatzel/toolbox/pull/6)

## [0.0.1] - 2025-02-13

### Added

- Add terminal layer by @Glatzel in [#1](https://github.com/Glatzel/toolbox/pull/1)

[2026.12.1]: https://github.com/Glatzel/toolbox/compare/v2026.12.0..v2026.12.1
[2026.12.0]: https://github.com/Glatzel/toolbox/compare/v2026.10.11..v2026.12.0
[2026.10.11]: https://github.com/Glatzel/toolbox/compare/v2026.10.5..v2026.10.11
[2026.10.5]: https://github.com/Glatzel/toolbox/compare/v2026.9.14..v2026.10.5
[2026.9.14]: https://github.com/Glatzel/toolbox/compare/v2026.9.10..v2026.9.14
[2026.9.10]: https://github.com/Glatzel/toolbox/compare/v2026.8.22..v2026.9.10
[2026.8.22]: https://github.com/Glatzel/toolbox/compare/v2026.8.4..v2026.8.22
[2026.8.4]: https://github.com/Glatzel/toolbox/compare/v2026.7.27..v2026.8.4
[2026.7.27]: https://github.com/Glatzel/toolbox/compare/v2026.7.19..v2026.7.27
[2026.7.19]: https://github.com/Glatzel/toolbox/compare/v2026.7.6..v2026.7.19
[2026.7.6]: https://github.com/Glatzel/toolbox/compare/v2026.5.29..v2026.7.6
[2026.5.29]: https://github.com/Glatzel/toolbox/compare/v2026.5.18..v2026.5.29
[2026.5.18]: https://github.com/Glatzel/toolbox/compare/v2026.5.14..v2026.5.18
[2026.5.14]: https://github.com/Glatzel/toolbox/compare/v2026.5.13..v2026.5.14
[2026.5.13]: https://github.com/Glatzel/toolbox/compare/v2026.5.1..v2026.5.13
[2026.5.1]: https://github.com/Glatzel/toolbox/compare/v2026.4.30..v2026.5.1
[2026.4.30]: https://github.com/Glatzel/toolbox/compare/v2026.4.16..v2026.4.30
[2026.4.16]: https://github.com/Glatzel/toolbox/compare/v2026.4.7..v2026.4.16
[2026.4.7]: https://github.com/Glatzel/toolbox/compare/v2026.4.3..v2026.4.7
[2026.4.3]: https://github.com/Glatzel/toolbox/compare/v2026.3.17..v2026.4.3
[2026.3.17]: https://github.com/Glatzel/toolbox/compare/v2026.3.14..v2026.3.17
[2026.3.14]: https://github.com/Glatzel/toolbox/compare/v0.0.38..v2026.3.14
[0.0.38]: https://github.com/Glatzel/toolbox/compare/v0.0.37..v0.0.38
[0.0.37]: https://github.com/Glatzel/toolbox/compare/v0.0.36..v0.0.37
[0.0.36]: https://github.com/Glatzel/toolbox/compare/v0.0.35..v0.0.36
[0.0.35]: https://github.com/Glatzel/toolbox/compare/v0.0.34..v0.0.35
[0.0.34]: https://github.com/Glatzel/toolbox/compare/v0.0.33..v0.0.34
[0.0.33]: https://github.com/Glatzel/toolbox/compare/v0.0.32..v0.0.33
[0.0.32]: https://github.com/Glatzel/toolbox/compare/v0.0.31..v0.0.32
[0.0.31]: https://github.com/Glatzel/toolbox/compare/v0.0.30..v0.0.31
[0.0.30]: https://github.com/Glatzel/toolbox/compare/v0.0.29..v0.0.30
[0.0.29]: https://github.com/Glatzel/toolbox/compare/v0.0.28..v0.0.29
[0.0.28]: https://github.com/Glatzel/toolbox/compare/v0.0.27..v0.0.28
[0.0.27]: https://github.com/Glatzel/toolbox/compare/v0.0.26..v0.0.27
[0.0.26]: https://github.com/Glatzel/toolbox/compare/v0.0.25..v0.0.26
[0.0.25]: https://github.com/Glatzel/toolbox/compare/v0.0.24..v0.0.25
[0.0.24]: https://github.com/Glatzel/toolbox/compare/v0.0.23..v0.0.24
[0.0.23]: https://github.com/Glatzel/toolbox/compare/v0.0.22..v0.0.23
[0.0.22]: https://github.com/Glatzel/toolbox/compare/v0.0.21..v0.0.22
[0.0.21]: https://github.com/Glatzel/toolbox/compare/v0.0.20..v0.0.21
[0.0.20]: https://github.com/Glatzel/toolbox/compare/v0.0.19..v0.0.20
[0.0.19]: https://github.com/Glatzel/toolbox/compare/v0.0.18..v0.0.19
[0.0.18]: https://github.com/Glatzel/toolbox/compare/v0.0.17..v0.0.18
[0.0.17]: https://github.com/Glatzel/toolbox/compare/v0.0.16..v0.0.17
[0.0.16]: https://github.com/Glatzel/toolbox/compare/v0.0.15..v0.0.16
[0.0.15]: https://github.com/Glatzel/toolbox/compare/v0.0.14..v0.0.15
[0.0.14]: https://github.com/Glatzel/toolbox/compare/v0.0.13..v0.0.14
[0.0.13]: https://github.com/Glatzel/toolbox/compare/v0.0.12..v0.0.13
[0.0.12]: https://github.com/Glatzel/toolbox/compare/v0.0.11..v0.0.12
[0.0.10]: https://github.com/Glatzel/toolbox/compare/v0.0.9..v0.0.10
[0.0.9]: https://github.com/Glatzel/toolbox/compare/v0.0.8..v0.0.9
[0.0.8]: https://github.com/Glatzel/toolbox/compare/v0.0.7..v0.0.8
[0.0.7]: https://github.com/Glatzel/toolbox/compare/v0.0.6..v0.0.7
[0.0.6]: https://github.com/Glatzel/toolbox/compare/v0.0.5..v0.0.6
[0.0.5]: https://github.com/Glatzel/toolbox/compare/v0.0.4..v0.0.5
[0.0.4]: https://github.com/Glatzel/toolbox/compare/v0.0.3..v0.0.4
[0.0.2]: https://github.com/Glatzel/toolbox/compare/v0.0.1..v0.0.2

<!-- generated by git-cliff -->
