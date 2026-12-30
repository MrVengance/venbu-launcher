Unicode True
Name "Venbu Blood Preview 0.3.0"
OutFile "Venbu-Blood-Setup-0.3.0-x64.exe"
InstallDir "$LOCALAPPDATA\Programs\VenbuBlood"
RequestExecutionLevel user
SetCompressor /SOLID lzma
Page instfiles
UninstPage uninstConfirm
UninstPage instfiles
Section
  SetOutPath "$INSTDIR"
  File "stage\VenbuBlood.exe"
  File "stage\VenbuBloodLauncher.exe"
  File "stage\LICENSE"
  File "stage\THIRD_PARTY_NOTICES.md"
  File "stage\resolved_notices.txt"
  File /r "stage\core-versions"
  ExecWait '"$INSTDIR\VenbuBloodLauncher.exe" --blood-test' $0
  IfErrors failed
  IntCmp $0 0 passed failed failed
  failed:
    MessageBox MB_OK|MB_ICONSTOP "Venbu Blood self-test failed ($0)." /SD IDOK
    SetErrorLevel 1
    Abort
  passed:
  WriteUninstaller "$INSTDIR\Uninstall.exe"
  CreateShortcut "$DESKTOP\Venbu Blood.lnk" "$INSTDIR\VenbuBloodLauncher.exe"
  CreateShortcut "$SMPROGRAMS\Venbu Blood.lnk" "$INSTDIR\VenbuBloodLauncher.exe"
  WriteRegStr HKCU "Software\Microsoft\Windows\CurrentVersion\Uninstall\VenbuBloodPreview" "DisplayName" "Venbu Blood Preview"
  WriteRegStr HKCU "Software\Microsoft\Windows\CurrentVersion\Uninstall\VenbuBloodPreview" "UninstallString" '"$INSTDIR\Uninstall.exe"'
SectionEnd
Section "Uninstall"
  Delete "$DESKTOP\Venbu Blood.lnk"
  Delete "$SMPROGRAMS\Venbu Blood.lnk"
  Delete "$INSTDIR\VenbuBlood.exe"
  Delete "$INSTDIR\VenbuBloodLauncher.exe"
  Delete "$INSTDIR\LICENSE"
  Delete "$INSTDIR\THIRD_PARTY_NOTICES.md"
  Delete "$INSTDIR\resolved_notices.txt"
  Delete "$INSTDIR\core-versions\venbu-core-*.jar"
  RMDir "$INSTDIR\core-versions"
  Delete "$INSTDIR\Uninstall.exe"
  RMDir "$INSTDIR"
  DeleteRegKey HKCU "Software\Microsoft\Windows\CurrentVersion\Uninstall\VenbuBloodPreview"
SectionEnd
