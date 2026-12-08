; Aimio 安装包（Inno Setup 6）。
; 构建：ISCC.exe installer\aimio.iss（先 cargo build --release -p aimio）
; 产物：dist\aimio-0.1.0-setup.exe

#define MyAppName "Aimio"
#define MyAppVersion "0.1.0"
#define MyAppPublisher "Aimio"
#define MyAppExeName "aimio.exe"

[Setup]
AppId={{8E4C1F52-6A3D-4B6E-9C21-37F0A5D8B412}
AppName={#MyAppName}
AppVersion={#MyAppVersion}
AppPublisher={#MyAppPublisher}
DefaultDirName={autopf}\Aimio
DefaultGroupName=Aimio
DisableProgramGroupPage=yes
OutputDir=..\dist
OutputBaseFilename=aimio-{#MyAppVersion}-setup
SetupIconFile=..\crates\aimio-app\assets\brand\aimio.ico
UninstallDisplayIcon={app}\{#MyAppExeName}
Compression=lzma2
SolidCompression=yes
WizardStyle=modern
ArchitecturesAllowed=x64compatible
ArchitecturesInstallIn64BitMode=x64compatible
PrivilegesRequired=admin

[Languages]
Name: "chinesesimplified"; MessagesFile: "ChineseSimplified.isl"

[Tasks]
Name: "desktopicon"; Description: "创建桌面快捷方式"; GroupDescription: "附加任务:"; Flags: unchecked

[Files]
Source: "..\target\release\{#MyAppExeName}"; DestDir: "{app}"; Flags: ignoreversion

[Icons]
Name: "{group}\Aimio"; Filename: "{app}\{#MyAppExeName}"
Name: "{autodesktop}\Aimio"; Filename: "{app}\{#MyAppExeName}"; Tasks: desktopicon

[Run]
Filename: "{app}\{#MyAppExeName}"; Description: "启动 Aimio"; Flags: nowait postinstall skipifsilent
