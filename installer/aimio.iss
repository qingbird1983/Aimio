; Aimio 安装包（Inno Setup 6）。
; 构建：ISCC.exe installer\aimio.iss（先 cargo build --release -p aimio）
; 产物：dist\aimio-{版本}-setup.exe

; 版本号自动从编译产物 exe 的版本资源读取（aimio/build.rs 由 workspace Cargo.toml 注入），
; 免除每次发版手动同步；资产命名约定 aimio-{版本}-setup.exe 是应用内更新的定位依据（ADR-0012）。
; 版本资源恒为四段（0.1.0.0），GetVersionComponents 取前三段（Major/Minor/Revision）拼 semver。
#define ExePath "..\target\release\aimio.exe"
#define VerA
#define VerB
#define VerC
#define VerD
#define VerOK GetVersionComponents(ExePath, VerA, VerB, VerC, VerD)
#if VerOK == ""
  #error "未能读取 aimio.exe 的版本资源：请先执行 cargo build --release -p aimio"
#endif
#define MyAppVersion Str(VerA) + "." + Str(VerB) + "." + Str(VerC)
#define MyAppName "Aimio"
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
; 应用内更新（ADR-0012）：覆盖升级前自动关闭仍在运行的 Aimio；
; 静默升级时旧进程通常在启动安装器后已自行退出，新版由 [Run] 的 skipifnotsilent 项按原用户权限重启。
CloseApplications=yes
RestartApplications=yes

[Languages]
Name: "chinesesimplified"; MessagesFile: "ChineseSimplified.isl"

[Tasks]
Name: "desktopicon"; Description: "创建桌面快捷方式"; GroupDescription: "附加任务:"; Flags: unchecked

[Registry]
; .md 文件关联：装好后在「打开方式」和「属性 → 更改」里可以选 Aimio；
; 不抢系统默认（Windows 10/11 的默认程序由用户在设置里确认）。
Root: HKA; Subkey: "Software\Classes\Aimio.md"; ValueType: string; ValueName: ""; ValueData: "Aimio Markdown 文档"; Flags: uninsdeletekey
Root: HKA; Subkey: "Software\Classes\Aimio.md\DefaultIcon"; ValueType: string; ValueName: ""; ValueData: "{app}\{#MyAppExeName},0"; Flags: uninsdeletekey
Root: HKA; Subkey: "Software\Classes\Aimio.md\shell\open\command"; ValueType: string; ValueName: ""; ValueData: """{app}\{#MyAppExeName}"" ""%1"""; Flags: uninsdeletekey
Root: HKA; Subkey: "Software\Classes\.md\OpenWithProgids"; ValueType: string; ValueName: "Aimio.md"; ValueData: ""; Flags: uninsdeletevalue
Root: HKA; Subkey: "Software\Classes\Applications\{#MyAppExeName}"; ValueType: string; ValueName: "FriendlyAppName"; ValueData: "Aimio"; Flags: uninsdeletekey
Root: HKA; Subkey: "Software\Classes\Applications\{#MyAppExeName}\shell\open\command"; ValueType: string; ValueName: ""; ValueData: """{app}\{#MyAppExeName}"" ""%1"""; Flags: uninsdeletekey
Root: HKA; Subkey: "Software\Classes\Applications\{#MyAppExeName}\SupportedTypes"; ValueType: string; ValueName: ".md"; ValueData: ""; Flags: uninsdeletevalue

[Files]
Source: "..\target\release\{#MyAppExeName}"; DestDir: "{app}"; Flags: ignoreversion

[Icons]
Name: "{group}\Aimio"; Filename: "{app}\{#MyAppExeName}"
Name: "{autodesktop}\Aimio"; Filename: "{app}\{#MyAppExeName}"; Tasks: desktopicon

[Run]
Filename: "{app}\{#MyAppExeName}"; Description: "启动 Aimio"; Flags: nowait postinstall skipifsilent
; 应用内静默升级（/VERYSILENT）时旧进程已在启动安装器后立即退出，Restart Manager
; 不会登记旧进程；用 runasoriginaluser 以原登录用户普通权限重新拉起新版 Aimio。
Filename: "{app}\{#MyAppExeName}"; Flags: nowait runasoriginaluser skipifnotsilent
