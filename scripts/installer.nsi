Unicode true
RequestExecutionLevel user
ManifestDPIAware true
SetCompressor /SOLID lzma
!include "MUI2.nsh"
!include "x64.nsh"

!define PRODUCT "WizTree Diff"
!define PUBLISHER "wiztreediff"
!define BINARY "wiztree-diff.exe"

; Test builds keep every shortcut and registry value outside the installed product.
!ifdef TEST_ID
  !define PRODUCT_KEY "Software\WizTreeDiff-test-${TEST_ID}"
  !define UNINSTALL_KEY "${PRODUCT_KEY}\Uninstall"
  !define START_LINK "$INSTDIR\menu.lnk"
  !define DESKTOP_LINK "$INSTDIR\desktop.lnk"
  InstallDir "${TEST_DIR}"
!else
  !define PRODUCT_KEY "Software\${PUBLISHER}\${PRODUCT}"
  !define UNINSTALL_KEY "Software\Microsoft\Windows\CurrentVersion\Uninstall\${PRODUCT}"
  !define START_LINK "$SMPROGRAMS\${PRODUCT}.lnk"
  !define DESKTOP_LINK "$DESKTOP\${PRODUCT}.lnk"
  InstallDir "$LOCALAPPDATA\${PRODUCT}"
!endif

Name "${PRODUCT}"
OutFile "${OUTPUT}"
InstallDirRegKey HKCU "${PRODUCT_KEY}" ""
VIProductVersion "${VERSION}.0"
VIAddVersionKey "ProductName" "${PRODUCT}"
VIAddVersionKey "ProductVersion" "${VERSION}"
VIAddVersionKey "FileDescription" "${PRODUCT} Setup"
VIAddVersionKey "FileVersion" "${VERSION}"
VIAddVersionKey "LegalCopyright" "${PUBLISHER}"

!define MUI_ICON "${APP_ICON}"
!define MUI_UNICON "${APP_ICON}"
!insertmacro MUI_PAGE_DIRECTORY
!insertmacro MUI_PAGE_INSTFILES
!define MUI_FINISHPAGE_RUN "$INSTDIR\${BINARY}"
!define MUI_FINISHPAGE_RUN_NOTCHECKED
!insertmacro MUI_PAGE_FINISH
!insertmacro MUI_UNPAGE_CONFIRM
!insertmacro MUI_UNPAGE_INSTFILES
!insertmacro MUI_LANGUAGE "SimpChinese"

Function .onInit
  ${IfNot} ${RunningX64}
    MessageBox MB_ICONSTOP "此安装包需要 64 位 Windows。" /SD IDOK
    Abort
  ${EndIf}
  SetRegView 64
  SetShellVarContext current
FunctionEnd

Section "WizTree Diff"
  SetOutPath "$INSTDIR"
  SetOverwrite on
  ClearErrors
  File "/oname=${BINARY}" "${INPUT}"
  IfErrors install_failed
  WriteUninstaller "$INSTDIR\uninstall.exe"
  IfErrors install_failed

  WriteRegStr HKCU "${PRODUCT_KEY}" "" "$INSTDIR"
  WriteRegStr HKCU "${UNINSTALL_KEY}" "DisplayName" "${PRODUCT}"
  WriteRegStr HKCU "${UNINSTALL_KEY}" "Publisher" "${PUBLISHER}"
  WriteRegStr HKCU "${UNINSTALL_KEY}" "DisplayVersion" "${VERSION}"
  WriteRegStr HKCU "${UNINSTALL_KEY}" "MainBinaryName" "${BINARY}"
  WriteRegStr HKCU "${UNINSTALL_KEY}" "DisplayIcon" '"$INSTDIR\${BINARY}"'
  WriteRegStr HKCU "${UNINSTALL_KEY}" "InstallLocation" "$INSTDIR"
  WriteRegStr HKCU "${UNINSTALL_KEY}" "UninstallString" '"$INSTDIR\uninstall.exe"'
  WriteRegStr HKCU "${UNINSTALL_KEY}" "QuietUninstallString" '"$INSTDIR\uninstall.exe" /S'
  WriteRegDWORD HKCU "${UNINSTALL_KEY}" "EstimatedSize" ${SIZE_KIB}
  WriteRegDWORD HKCU "${UNINSTALL_KEY}" "NoModify" 1
  WriteRegDWORD HKCU "${UNINSTALL_KEY}" "NoRepair" 1
  IfErrors install_failed
  CreateShortcut "${START_LINK}" "$INSTDIR\${BINARY}"
  CreateShortcut "${DESKTOP_LINK}" "$INSTDIR\${BINARY}"
  Goto done
  install_failed:
    SetErrorLevel 1
    Abort "安装失败。请关闭正在运行的 WizTree Diff，并确认安装目录可写。"
  done:
SectionEnd

Section "Uninstall"
  SetRegView 64
  SetShellVarContext current
  ClearErrors
  Delete "$INSTDIR\${BINARY}"
  ${If} ${Errors}
    SetErrorLevel 1
    Abort "请先关闭正在运行的 WizTree Diff。"
  ${EndIf}
  ReadRegStr $0 HKCU "${PRODUCT_KEY}" ""
  ${If} $0 == $INSTDIR
    Delete "${START_LINK}"
    Delete "${DESKTOP_LINK}"
    DeleteRegKey HKCU "${UNINSTALL_KEY}"
    DeleteRegKey HKCU "${PRODUCT_KEY}"
  ${EndIf}
  Delete "$INSTDIR\uninstall.exe"
  RMDir "$INSTDIR"
SectionEnd
