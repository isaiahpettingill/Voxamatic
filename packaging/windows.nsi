Unicode True
!include "MUI2.nsh"
!include "x64.nsh"
Name "Voxamatic"
OutFile "..\target\Voxamatic-Setup-x64.exe"
InstallDir "$LOCALAPPDATA\Programs\Voxamatic"
RequestExecutionLevel user
SetCompressor /SOLID lzma
!define APPKEY "Software\Microsoft\Windows\CurrentVersion\Uninstall\Voxamatic"
!insertmacro MUI_PAGE_DIRECTORY
!insertmacro MUI_PAGE_INSTFILES
!insertmacro MUI_UNPAGE_CONFIRM
!insertmacro MUI_UNPAGE_INSTFILES
!insertmacro MUI_LANGUAGE "English"
Function .onInit
  ${IfNot} ${RunningX64}
    MessageBox MB_OK "Voxamatic requires 64-bit Windows."
    Abort
  ${EndIf}
FunctionEnd
Section "Studio"
  SetOutPath "$INSTDIR"
  File "..\target\release\voxamatic.exe"
  File "..\LICENSE"
  WriteUninstaller "$INSTDIR\Uninstall.exe"
  CreateShortcut "$SMPROGRAMS\Voxamatic.lnk" "$INSTDIR\voxamatic.exe"
  WriteRegStr HKCU "${APPKEY}" "DisplayName" "Voxamatic"
  WriteRegStr HKCU "${APPKEY}" "DisplayIcon" "$INSTDIR\voxamatic.exe"
  WriteRegStr HKCU "${APPKEY}" "UninstallString" '"$INSTDIR\Uninstall.exe"'
  WriteRegStr HKCU "Software\Classes\Voxamatic.Game" "" "Voxamatic Cartridge"
  WriteRegStr HKCU "Software\Classes\Voxamatic.Game\shell\open\command" "" '"$INSTDIR\voxamatic.exe" "%1"'
  WriteRegStr HKCU "Software\Classes\.vxgame\OpenWithProgids" "Voxamatic.Game" ""
  ReadRegStr $0 HKCU "Software\Classes\.vxgame" ""
  StrCmp $0 "" 0 +2
  WriteRegStr HKCU "Software\Classes\.vxgame" "" "Voxamatic.Game"
  System::Call 'shell32::SHChangeNotify(i 0x08000000, i 0, p 0, p 0)'
SectionEnd
Section "Uninstall"
  Delete "$SMPROGRAMS\Voxamatic.lnk"
  Delete "$INSTDIR\voxamatic.exe"
  Delete "$INSTDIR\LICENSE"
  Delete "$INSTDIR\Uninstall.exe"
  RMDir "$INSTDIR"
  DeleteRegKey HKCU "${APPKEY}"
  DeleteRegKey HKCU "Software\Classes\Voxamatic.Game"
  DeleteRegValue HKCU "Software\Classes\.vxgame\OpenWithProgids" "Voxamatic.Game"
  ReadRegStr $0 HKCU "Software\Classes\.vxgame" ""
  StrCmp $0 "Voxamatic.Game" 0 +2
  DeleteRegValue HKCU "Software\Classes\.vxgame" ""
  System::Call 'shell32::SHChangeNotify(i 0x08000000, i 0, p 0, p 0)'
SectionEnd
