Unicode True
!include "MUI2.nsh"
!include "x64.nsh"
!include "FileFunc.nsh"
Var Updating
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
  ${GetParameters} $0
  ClearErrors
  ${GetOptions} $0 "/UPDATE" $1
  IfErrors +2
  StrCpy $Updating 1
FunctionEnd
Section "Studio"
  SetOutPath "$INSTDIR"
  ${If} $Updating == 1
    Sleep 1200
  ${EndIf}
  File "..\target\release\voxamatic.exe"
  File "..\target\release\node.exe"
  File "..\target\release\compiler.mjs"
  File "..\target\release\Node-LICENSE.txt"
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
  ${If} $Updating == 1
    ReadEnvStr $1 "VOXAMATIC_REOPEN"
    ${If} $1 == ""
      Exec '"$INSTDIR\voxamatic.exe"'
    ${Else}
      Exec '"$INSTDIR\voxamatic.exe" "$1"'
    ${EndIf}
  ${EndIf}
SectionEnd
Section "Uninstall"
  Delete "$SMPROGRAMS\Voxamatic.lnk"
  Delete "$INSTDIR\voxamatic.exe"
  Delete "$INSTDIR\node.exe"
  Delete "$INSTDIR\compiler.mjs"
  Delete "$INSTDIR\Node-LICENSE.txt"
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
