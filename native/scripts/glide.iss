[Setup]
AppId=ProjectGlideNativePreview
AppName=Project Glide Native Preview
AppVersion=0.6.0-preview
DefaultDirName={localappdata}\Programs\ProjectGlideNative
PrivilegesRequired=lowest
ArchitecturesAllowed=x64compatible
OutputDir=..\dist
OutputBaseFilename=Glide-Native-Setup
UninstallDisplayIcon={app}\glide-native.exe
DisableProgramGroupPage=yes
[Files]
Source: "..\target\release\buadive.exe"; DestDir: "{app}"; DestName: "glide-native.exe"
Source: "..\..\THIRD_PARTY_NOTICES.md"; DestDir: "{app}"
Source: "..\..\LICENSE"; DestDir: "{app}"
[Icons]
Name: "{userprograms}\Project Glide Native Preview"; Filename: "{app}\glide-native.exe"
