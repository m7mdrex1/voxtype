// Creates native Desktop & Start Menu shortcuts (Windows) or .desktop launcher (Linux)
// pointing directly to the compiled native VoxType binary.
import { execFileSync } from "child_process";
import fs from "fs";
import os from "os";
import path from "path";

const root = path.resolve(".");
const iconIco = path.join(root, "src-tauri", "icons", "icon.ico");
const iconPng = path.join(root, "src-tauri", "icons", "icon.png");

if (process.platform === "win32") {
  const exePath = path.join(root, "src-tauri", "target", "release", "voxtype.exe");
  if (!fs.existsSync(exePath)) {
    console.error(`Release binary not found at ${exePath}. Build it first with: npm run tauri build`);
    process.exit(1);
  }

  const desktop = path.join(os.homedir(), "Desktop");
  const startMenu = path.join(
    process.env.APPDATA || path.join(os.homedir(), "AppData", "Roaming"),
    "Microsoft",
    "Windows",
    "Start Menu",
    "Programs"
  );

  for (const dir of [desktop, startMenu]) {
    if (!fs.existsSync(dir)) continue;
    const lnk = path.join(dir, "VoxType.lnk");
    const ps = [
      `$ws = New-Object -ComObject WScript.Shell`,
      `$s = $ws.CreateShortcut('${lnk}')`,
      `$s.TargetPath = '${exePath}'`,
      `$s.WorkingDirectory = '${root}'`,
      `$s.IconLocation = '${iconIco}'`,
      `$s.Description = 'VoxType — Native AI Voice Dictation & Speak-to-Edit'`,
      `$s.Save()`,
    ].join("; ");
    execFileSync("powershell", ["-NoProfile", "-Command", ps], { stdio: "inherit" });
    console.log(`[OK] Created Windows shortcut: ${lnk}`);
  }
} else if (process.platform === "linux") {
  const binPath = path.join(root, "src-tauri", "target", "release", "voxtype");
  const appsDir = path.join(os.homedir(), ".local", "share", "applications");
  fs.mkdirSync(appsDir, { recursive: true });
  const desktopFile = path.join(appsDir, "voxtype.desktop");
  fs.writeFileSync(
    desktopFile,
    [
      "[Desktop Entry]",
      "Type=Application",
      "Name=VoxType",
      "Comment=Ultra-fast Native AI Voice Dictation & Speak-to-Edit",
      `Exec="${binPath}"`,
      `Path=${root}`,
      `Icon=${iconPng}`,
      "Terminal=false",
      "Categories=Utility;AudioVideo;",
      "",
    ].join("\n")
  );
  fs.chmodSync(desktopFile, 0o755);
  console.log(`[OK] Created Linux desktop launcher: ${desktopFile}`);
}
