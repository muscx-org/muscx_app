# Desktop dependency review

## Windows alpha review, 2026-12-27

A refreshed full-lockfile scan reports **RUSTSEC-2026-0724 in zbus 5.19.0**,
through GPUI's Linux/FreeBSD ashpd/oo7 dependencies. It is not fixed in this
checkout. The supported Windows x64 workspace graph excludes zbus entirely.
The alpha policy records only this exact advisory/package/version/target tuple;
on every audit, Cargo's platform-filtered, all-feature workspace metadata must
independently prove it is absent. If it enters the Windows graph, metadata fails,
the lockfile changes, or another advisory appears, the audit fails. The original
finding remains visible in the full JSON report alongside the target assessment.
Linux desktop release remains blocked pending a migration to patched upstream
dependencies. See the [upstream fix](https://github.com/z-galaxy/zbus/pull/2251).

`scripts/test-desktop-audit.ps1` covers admission of the exact non-shipping tuple,
rejection when it enters the Windows graph, invalid metadata, unknown findings,
changed lockfiles and malformed audit reports. Existing maintenance-warning
approvals are unchanged. The earlier zero-vulnerability snapshot below predates
this advisory.

## Earlier review

Revalidated 2026-12-27 against Cargo.lock SHA-256 `5364CE1F5A45D42B8DC1213060C3750DA085755107C7230FB63BF4CBA3BA0A27` and refreshed RustSec database commit `3efcfee55d810116c8a14adfd04077b56cf006b0`: zero reported vulnerabilities and the same 15 approved maintenance-warning tuples. The hash policy was deliberately synchronized without adding advisory exceptions. `scripts/test-desktop-audit.ps1` exercises lockfile/advisory rejection and malformed-report rejection using isolated synthetic fixtures.

The fresh RustSec audit found three advisories against `serde_json 1.0.154`: [RUSTSEC-2026-0649](https://rustsec.org/advisories/RUSTSEC-2026-0649.html), [RUSTSEC-2026-0650](https://rustsec.org/advisories/RUSTSEC-2026-0650.html), and [RUSTSEC-2026-0659](https://rustsec.org/advisories/RUSTSEC-2026-0659.html). The lockfile now uses patched `serde_json 1.0.157`. Yanked serde/serde_core/serde_derive, pin-project-lite and sha2 entries were also replaced with compatible versions.

The follow-up audit reports zero known vulnerabilities and zero yanked packages. It retains 15 **maintenance warnings**, listed exactly in `desktop-audit-policy.json`. These are transitive components of GPUI/platform support/build dependencies: async-std, basic-toml, instant, paste, pin-utils, proc-macro-error2, rustls-pemfile, rustybuzz (two versions), ttf-parser (three versions), zbus_names, zvariant and zvariant_derive. The Windows artifact and full cross-platform workspace graph are different scopes; the full lockfile is audited rather than silently hiding platform-specific warnings.

The exception is only for those exact maintenance-warning tuples at the reviewed Cargo.lock SHA-256. It grants no vulnerability or yanked-package exception and makes no claim of exploitability analysis. Replacing these dependencies requires GPUI/upstream migrations; keep the native GPUI pin until those changes can be validated. `proc-macro-error2` also emits an existing future-compatibility notice; track an upstream replacement before a compiler update makes it an error.

Run `./scripts/audit-desktop.ps1 -AuditTool ./outputs/release-tools/bin/cargo-audit.exe` locally, or use the CI audit job. `-Offline` reuses an already fetched advisory database and is only suitable for a same-session repeat. New vulnerabilities, new/yanked warnings, changed lockfiles, unavailable tools/databases and invalid audit reports fail the release check. Refresh the database before releasing; a clean audit is not proof that all defects are known.
