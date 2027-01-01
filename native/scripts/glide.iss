[Setup]
AppId=ProjectGlideNativePreview
AppName=GlideForth
AppVersion=0.6.0-preview
DefaultDirName={localappdata}\Programs\ProjectGlideNative
PrivilegesRequired=lowest
ArchitecturesAllowed=x64compatible
OutputDir=..\dist
OutputBaseFilename=GlideForth-Setup
UninstallDisplayIcon={app}\glide-native.exe
DisableProgramGroupPage=yes
[Files]
Source: "..\target\release\buadive.exe"; DestDir: "{app}"; DestName: "glide-native.exe"
Source: "..\..\THIRD_PARTY_NOTICES.md"; DestDir: "{app}"
Source: "..\..\LICENSE"; DestDir: "{app}"
[InstallDelete]
Type: files; Name: "{userprograms}\Project Glide Native Preview.lnk"
[Icons]
Name: "{userprograms}\GlideForth"; Filename: "{app}\glide-native.exe"
