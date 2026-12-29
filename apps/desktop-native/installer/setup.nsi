; Local per-user native candidate. Distinct from the existing Tauri installer.
Unicode true
RequestExecutionLevel user
CRCCheck force
AllowSkipFiles off
!include "MUI2.nsh"
!include "LogicLib.nsh"
!include "x64.nsh"
!ifndef VERSION
  !error "Pass the locked Cargo package version"
!endif
!define APP_KEY "Software\Microsoft\Windows\CurrentVersion\Uninstall\ManagerHubNative"
!define APP_EXE "managerhub-desktop-native.exe"
!define APP_DIR "$LOCALAPPDATA\Programs\ManagerHub Native"

Name "ManagerHub Native"
OutFile "ManagerHub-Native-Setup.exe"
InstallDir "${APP_DIR}"
SetCompressor /SOLID lzma
ShowInstDetails show
ShowUninstDetails show
!define MUI_ICON "icon.ico"
!define MUI_UNICON "icon.ico"
!define MUI_HEADERIMAGE
!define MUI_HEADERIMAGE_RIGHT
!define MUI_HEADERIMAGE_BITMAP "nsis-header.bmp"
!define MUI_HEADERIMAGE_UNBITMAP "nsis-header.bmp"
!define MUI_WELCOMEFINISHPAGE_BITMAP "nsis-welcome.bmp"
!define MUI_UNWELCOMEFINISHPAGE_BITMAP "nsis-welcome.bmp"
!define MUI_WELCOMEPAGE_TITLE "ManagerHub — Tactical & Live Studio"
!define MUI_WELCOMEPAGE_TEXT "Install ManagerHub Native (Rust + GPUI) for Football Manager live scouting, tactical analysis, and CAS-verified editing.$\r$\n$\r$\n100% local-first. Your original save files are never modified."
!define MUI_FINISHPAGE_RUN "$INSTDIR\current\${APP_EXE}"
!define MUI_FINISHPAGE_RUN_TEXT "Launch ManagerHub now"
!define MUI_FINISHPAGE_RUN_NOTCHECKED
!define MUI_ABORTWARNING
!insertmacro MUI_PAGE_WELCOME
!insertmacro MUI_PAGE_INSTFILES
!insertmacro MUI_PAGE_FINISH
!insertmacro MUI_UNPAGE_CONFIRM
!insertmacro MUI_UNPAGE_INSTFILES
!insertmacro MUI_LANGUAGE "English"
!insertmacro MUI_LANGUAGE "Vietnamese"

; Serialize install and uninstall for the current Windows session.
!macro LockSetup
  System::Call 'kernel32::CreateMutexW(p0, i0, w "Local\ManagerHub.Native.Setup") p.r1 ?e'
  Pop $0
  ${If} $1 == 0
  ${OrIf} $0 == 183
    MessageBox MB_ICONSTOP|MB_OK "Another setup operation may be running." /SD IDOK
    Abort
  ${EndIf}
!macroend

; A missing file is permitted; a reparse point is not. No custom install path.
!macro CheckOrdinary PATH
  System::Call 'kernel32::GetFileAttributesW(w "${PATH}") i.r0'
  ${If} $0 != -1
    IntOp $0 $0 & 0x400
    ${If} $0 != 0
      Abort
    ${EndIf}
  ${EndIf}
!macroend
!macro CheckPayload DIR
  !insertmacro CheckOrdinary "${DIR}"
  !insertmacro CheckOrdinary "${DIR}\${APP_EXE}"
  !insertmacro CheckOrdinary "${DIR}\THIRD-PARTY-NOTICES.txt"
  !insertmacro CheckOrdinary "${DIR}\BeVietnamPro-OFL.txt"
  !insertmacro CheckOrdinary "${DIR}\release-manifest.json"
!macroend

; No recursive deletion or shared application data path.
!macro RemovePayload DIR
  Delete "${DIR}\${APP_EXE}"
  Delete "${DIR}\THIRD-PARTY-NOTICES.txt"
  Delete "${DIR}\BeVietnamPro-OFL.txt"
  Delete "${DIR}\release-manifest.json"
  RMDir "${DIR}"
!macroend

Function .onInit
  !insertmacro LockSetup
  SetShellVarContext current
  ${IfNot} ${RunningX64}
    MessageBox MB_ICONSTOP|MB_OK "ManagerHub Native requires an x64 Windows system." /SD IDOK
    Abort
  ${EndIf}
  StrCpy $INSTDIR "${APP_DIR}"
  !insertmacro CheckOrdinary "$LOCALAPPDATA\Programs"
  !insertmacro CheckOrdinary "$INSTDIR"
  !insertmacro CheckOrdinary "$INSTDIR\Uninstall.exe"
  !insertmacro CheckPayload "$INSTDIR\current"
  !insertmacro CheckOrdinary "$INSTDIR\next"
  !insertmacro CheckOrdinary "$INSTDIR\previous"
  IfFileExists "$INSTDIR\next" recovery
  IfFileExists "$INSTDIR\next\*.*" recovery
  IfFileExists "$INSTDIR\previous" recovery
  IfFileExists "$INSTDIR\previous\*.*" recovery
  IfFileExists "$INSTDIR\*.*" 0 ready
  ReadRegStr $0 HKCU "${APP_KEY}" "InstallLocation"
  StrCmp $0 $INSTDIR ready
  MessageBox MB_ICONSTOP|MB_OK "This folder is not a registered ManagerHub Native installation." /SD IDOK
  Abort
recovery:
  MessageBox MB_ICONSTOP|MB_OK "A previous stage is still present. Review the installation folder before retrying." /SD IDOK
  Abort
ready:
FunctionEnd

Section "ManagerHub Native"
  ; Stage all files together, then rename the directory. A locked application
  ; must not be killed or overwritten. Leave a prior stage intact on conflict.
  SetOutPath "$INSTDIR\next"
  SetOverwrite on
  ClearErrors
  File "payload\managerhub-desktop-native.exe"
  File "payload\THIRD-PARTY-NOTICES.txt"
  File "payload\BeVietnamPro-OFL.txt"
  File "payload\release-manifest.json"
  IfErrors failed
  SetOutPath "$INSTDIR"
  IfFileExists "$INSTDIR\current\*.*" 0 publish
  ClearErrors
  Rename "$INSTDIR\current" "$INSTDIR\previous"
  IfErrors failed
publish:
  ClearErrors
  Rename "$INSTDIR\next" "$INSTDIR\current"
  IfErrors restore
  WriteUninstaller "$INSTDIR\Uninstall.exe"
  IfErrors rollback
  WriteRegStr HKCU "${APP_KEY}" "DisplayName" "ManagerHub Native"
  WriteRegStr HKCU "${APP_KEY}" "Publisher" "ManagerHub Studio"
  WriteRegStr HKCU "${APP_KEY}" "URLInfoAbout" "https://github.com/vitoo16/ManagerHub"
  WriteRegStr HKCU "${APP_KEY}" "DisplayVersion" "${VERSION}"
  WriteRegStr HKCU "${APP_KEY}" "InstallLocation" "$INSTDIR"
  WriteRegStr HKCU "${APP_KEY}" "DisplayIcon" "$INSTDIR\current\${APP_EXE}"
  WriteRegStr HKCU "${APP_KEY}" "UninstallString" '$\"$INSTDIR\Uninstall.exe$\"'
  WriteRegStr HKCU "${APP_KEY}" "QuietUninstallString" '$\"$INSTDIR\Uninstall.exe$\" /S'
  WriteRegDWORD HKCU "${APP_KEY}" "NoModify" 1
  WriteRegDWORD HKCU "${APP_KEY}" "NoRepair" 1
  IfErrors registration_error
  SetOutPath "$INSTDIR\current"
  CreateShortCut "$SMPROGRAMS\ManagerHub Native.lnk" "$INSTDIR\current\${APP_EXE}"
  CreateShortCut "$DESKTOP\ManagerHub Native.lnk" "$INSTDIR\current\${APP_EXE}"
  IfErrors registration_error
  IfFileExists "$INSTDIR\previous\*.*" 0 done
  !insertmacro RemovePayload "$INSTDIR\previous"
  IfFileExists "$INSTDIR\previous\*.*" registration_error
  Goto done
rollback:
  Rename "$INSTDIR\current" "$INSTDIR\next"
restore:
  IfFileExists "$INSTDIR\previous\*.*" 0 failed
  Rename "$INSTDIR\previous" "$INSTDIR\current"
failed:
  SetOutPath "$INSTDIR"
  !insertmacro RemovePayload "$INSTDIR\next"
  ; Only empty directories can be removed; registered installs stay in place.
  RMDir "$INSTDIR"
  MessageBox MB_ICONSTOP|MB_OK "Installation failed. Close ManagerHub Native and review the installation folder." /SD IDOK
  SetErrorLevel 2
  Abort
registration_error:
  ; Do not delete a successfully staged program after a shortcut/registry
  ; failure. Keep both versions for recovery rather than claiming success.
  MessageBox MB_ICONSTOP|MB_OK "Program files staged, but Windows registration failed. Review the installation folder." /SD IDOK
  SetErrorLevel 2
  Abort
done:
SectionEnd

Function un.onInit
  !insertmacro LockSetup
  SetShellVarContext current
  StrCmp $INSTDIR "${APP_DIR}" 0 refuse
  ReadRegStr $0 HKCU "${APP_KEY}" "InstallLocation"
  StrCmp $0 $INSTDIR 0 refuse
  !insertmacro CheckOrdinary "$LOCALAPPDATA\Programs"
  !insertmacro CheckOrdinary "$INSTDIR"
  !insertmacro CheckOrdinary "$INSTDIR\Uninstall.exe"
  !insertmacro CheckPayload "$INSTDIR\current"
  !insertmacro CheckPayload "$INSTDIR\previous"
  !insertmacro CheckPayload "$INSTDIR\next"
  Goto ready
refuse:
  Abort
ready:
FunctionEnd

Section "Uninstall"
  ; Remove only known program files, never recursively remove any directory.
  ClearErrors
  Delete "$INSTDIR\current\${APP_EXE}"
  IfErrors locked
  !insertmacro RemovePayload "$INSTDIR\current"
  !insertmacro RemovePayload "$INSTDIR\previous"
  !insertmacro RemovePayload "$INSTDIR\next"
  IfFileExists "$INSTDIR\current\${APP_EXE}" locked
  IfFileExists "$INSTDIR\previous\${APP_EXE}" locked
  IfFileExists "$INSTDIR\next\${APP_EXE}" locked
  Delete "$SMPROGRAMS\ManagerHub Native.lnk"
  Delete "$DESKTOP\ManagerHub Native.lnk"
  DeleteRegKey HKCU "${APP_KEY}"
  Delete "$INSTDIR\Uninstall.exe"
  RMDir "$INSTDIR"
  Goto done
locked:
  MessageBox MB_ICONSTOP|MB_OK "Close ManagerHub Native before uninstalling." /SD IDOK
  SetErrorLevel 2
  Abort
done:
SectionEnd
