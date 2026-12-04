"""Build the AndroidX reference APK using the repository's Android SDK tools."""
import hashlib
import json
from pathlib import Path
import subprocess
import sys
import urllib.request
from zipfile import ZipFile

from scenes import CASES, SIZE, STEPS, write_scenes

ROOT = Path(__file__).resolve().parents[2]
HERE = Path(__file__).resolve().parent
SDK = ROOT / "codes/shiraz-core/.deps/android-sdk"
DEPS = {
    "androidx/constraintlayout/constraintlayout/2.2.1/constraintlayout-2.2.1.aar":
        "30f8d79b782d283a90f0b6f7369169d9cf560091537fdd6056d1daa9f3033763",
    "androidx/constraintlayout/constraintlayout-core/1.1.1/constraintlayout-core-1.1.1.jar":
        "3c2054328328831eb6e69b4014f6ef9faa117fd4b811929f3a91d3db375f2c02",
    "androidx/core/core/1.12.0/core-1.12.0.aar":
        "42ffa7ca47d7ba8fe1d874c57ef9c7111bc41a2b0c0c21518a39e07d222ded8b",
    "com/android/tools/r8/8.9.35/r8-8.9.35.jar":
        "204b2fc2b0f4e888dc0ef748b58090def1bf4185068d36abbb94841dbc7107a8",
}
MAVEN = "https://dl.google.com/dl/android/maven2/"


def run(*args):
    subprocess.run(args, check=True)


def artifact(cache, remote, sha256):
    path = cache / Path(remote).name
    data = path.read_bytes() if path.exists() else urllib.request.urlopen(MAVEN + remote, timeout=30).read()
    if hashlib.sha256(data).hexdigest() != sha256:
        raise ValueError(f"Unexpected digest for {path.name}")
    if not path.exists():
        path.write_bytes(data)
    return path


def build(work, cache, receiver=""):
    work.mkdir(parents=True, exist_ok=True)
    cache.mkdir(parents=True, exist_ok=True)
    archive, engine, core, r8 = (artifact(cache, remote, sha) for remote, sha in DEPS.items())
    if not (SDK / "android.jar").exists():
        sys.path.insert(0, str(ROOT / "codes/shiraz-core/scripts"))
        from build_apk_fixture import tools
        tools()

    res = work / "res"
    write_scenes(res)
    jars = []
    for library in (archive, core):
        with ZipFile(library) as aar:
            jar = work / (library.stem + ".jar")
            jar.write_bytes(aar.read("classes.jar"))
            jars.append(jar)
            for entry in aar.namelist():
                if entry.startswith("res/") and not entry.endswith("/"):
                    target = res / entry.removeprefix("res/")
                    if target.parent.name.startswith("values"):
                        target = target.with_name(library.stem.split("-")[0] + "_" + target.name)
                    target.parent.mkdir(parents=True, exist_ok=True)
                    target.write_bytes(aar.read(entry))
    sdk_jar = SDK / "android.jar"
    compiled = work / "compiled.zip"
    apk = work / "motion-parity.apk"
    generated = work / "sources"
    classes = work / "classes"
    dex = work / "dex"
    for folder in (generated, classes, dex):
        folder.mkdir(exist_ok=True)
    aapt = SDK / "aapt2"
    run(aapt, "compile", "--dir", res, "-o", compiled)
    run(aapt, "link", "-o", apk, "--manifest", HERE / "AndroidManifest.xml",
        "-I", sdk_jar, "--java", generated, "--extra-packages", "androidx.constraintlayout.widget:androidx.core",
        "--auto-add-overlay", compiled)
    layouts = ", ".join(f"R.layout.{case}" for case in CASES)
    cases = generated / "Cases.java"
    cases.write_text(f"package org.spectreos.motionparity; final class Cases {{ "
                     f"static final int[] LAYOUTS = {{{layouts}}}; "
                     f"static final int FRAME = {SIZE}, STEPS = {STEPS}; "
                     f"static final String RECEIVER = {json.dumps(receiver)}; }}")
    run("javac", "--release", "8", "-classpath", ":".join(map(str, [sdk_jar, *jars])),
        "-d", classes, HERE / "CaptureActivity.java", *generated.rglob("*.java"))
    class_jar = work / "fixture.jar"
    run("jar", "cf", class_jar, "-C", classes, ".")
    rules = work / "r8.pro"
    rules.write_text("""-dontwarn **
-dontobfuscate
-dontoptimize
-keep class org.spectreos.motionparity.CaptureActivity { *; }
-keep class androidx.constraintlayout.motion.widget.MotionLayout { *; }
""")
    run("java", "-cp", r8, "com.android.tools.r8.R8", "--min-api", "27", "--lib", sdk_jar,
        "--pg-conf", rules, "--output", dex, class_jar, engine, *jars)
    with ZipFile(apk, "a") as output:
        for part in sorted(dex.glob("classes*.dex")):
            output.write(part, part.name)
    key = cache / "fixture-signing.p12"
    if not key.exists():
        run("keytool", "-genkeypair", "-keystore", key, "-storepass", "android",
            "-keypass", "android", "-alias", "fixture", "-dname", "CN=Local MotionLayout fixture",
            "-keyalg", "RSA", "-keysize", "2048", "-validity", "10000")
    run("jarsigner", "-keystore", key, "-storepass", "android", apk, "fixture")
    return apk


if __name__ == "__main__":
    print(build(Path(sys.argv[1]).resolve(), Path(sys.argv[2]).resolve()))
