import hashlib, json, os, pathlib, zipfile
version, tag, commit = (os.environ[k] for k in ("PACKAGE_VERSION", "RELEASE_TAG", "SOURCE_SHA"))
if tag not in ("alpha", f"desktop-v{version}"):
    raise SystemExit("Release tag/version mismatch")
name = f"muscx-{version}-windows-x64"
archive = pathlib.Path("artifacts") / f"{name}.zip"
expected = archive.with_suffix(".zip.sha256").read_text().strip().split()
if len(expected) != 2 or expected[1] != archive.name:
    raise SystemExit("Invalid checksum file")
if hashlib.sha256(archive.read_bytes()).hexdigest().lower() != expected[0].lower():
    raise SystemExit("Archive checksum mismatch")
with zipfile.ZipFile(archive) as package:
    manifest = json.loads(package.read(f"{name}/manifest.json"))
    executable = package.read(f"{name}/muscx_app.exe")
    if manifest.get("runtimeBundled") is not True:
        raise SystemExit("The desktop release must bundle the pinned runtime")
    policy_bytes = package.read(f"{name}/licenses/libmpv/runtime.json")
    policy_hash = hashlib.sha256(policy_bytes).hexdigest()
    if policy_hash.lower() != os.environ["RUNTIME_POLICY_SHA256"].lower():
        raise SystemExit("Runtime policy checksum mismatch")
    runtime = manifest.get("runtime", {})
    policy = json.loads(policy_bytes)
    if (runtime.get("policySha256", "").lower() != policy_hash.lower()
        or runtime.get("archiveSha256") != policy["archiveSha256"]
        or runtime.get("archiveUrl") != policy["archiveUrl"]
        or runtime.get("version") != policy["version"]
        or runtime.get("license") != policy["license"]):
        raise SystemExit("Runtime manifest does not match the pinned policy")
    for entry in policy["files"]:
        payload = package.read(f"{name}/{entry['path']}")
        if hashlib.sha256(payload).hexdigest().lower() != entry["sha256"].lower():
            raise SystemExit(f"Runtime checksum mismatch: {entry['path']}")
    package.getinfo(f"{name}/licenses/libmpv/README.md")
    package.getinfo(f"{name}/licenses/libmpv/COPYING.GPLv3")
if manifest["version"] != version or manifest["sourceCommit"] != commit or manifest["sourceModified"]:
    raise SystemExit("Package does not match the checked source")
if hashlib.sha256(executable).hexdigest().lower() != manifest["exeSha256"].lower():
    raise SystemExit("Executable checksum mismatch")

setup = pathlib.Path("artifacts") / f"{name}-setup.exe"
setup_sum = setup.with_suffix(".exe.sha256").read_text().strip().split()
if len(setup_sum) != 2 or setup_sum[1] != setup.name or hashlib.sha256(setup.read_bytes()).hexdigest().lower() != setup_sum[0].lower():
    raise SystemExit("Installer checksum mismatch")
receipt = json.loads(setup.with_suffix(".exe.json").read_text(encoding="utf-8-sig"))
if (receipt["version"] != version or receipt["sourceCommit"] != commit or receipt["sourceModified"]
    or receipt["platform"] != "windows-x64" or receipt["scope"] != "current-user"
    or receipt["installerSha256"].lower() != setup_sum[0].lower()
    or receipt["archiveSha256"].lower() != expected[0].lower()
    or receipt["compilerPolicySha256"].lower() != os.environ["COMPILER_POLICY_SHA256"].lower()):
    raise SystemExit("Installer provenance mismatch")
print("Verified portable payload, runtime, installer and source identity.")
