; Zwico 每用户安装包脚本（NSIS 3.x）
; 生成：target/installer/Zwico_<版本>_x64-setup.exe（`cargo build-installer`）
;
; 设计要点：
; - RequestExecutionLevel user + 装到 $LOCALAPPDATA\Programs\Zwico：不需要管理员，不弹 UAC。
; - exe 已静态链接 CRT（见 .cargo/config.toml），安装包里不需要 VC++ 运行时。
; - 应用数据在 %APPDATA%\dev.qoder.rsicon（config.json / undo.json / generated-icons）；
;   卸载时保留，只删程序目录与快捷方式。
; - 应用关窗即隐藏到托盘常驻：安装/卸载前用 taskkill /F /T 结束运行中的实例，避免覆盖失败。
; - 可从旧版 Tauri（≤ v0.0.4）升级：清掉 $LOCALAPPDATA\Zwico 旧程序目录、旧卸载登记、
;   旧 WebView 数据与旧开始菜单快捷方式；保留 %APPDATA% 配置并更新开机自启动指向新路径。
; - 安装界面语言按系统界面语言自动选择（中文 / English），不弹语言选择框。

Unicode true

!include "MUI2.nsh"
!include "FileFunc.nsh"

!define APP_NAME       "Zwico"
!define APP_EXE        "Zwico.exe"
!define APP_PUBLISHER  "9Vcc"
!define APP_URL        "https://github.com/9Vcc/Zwico"
!define UNINST_KEY     "Software\Microsoft\Windows\CurrentVersion\Uninstall\Zwico"
!define RUN_KEY        "Software\Microsoft\Windows\CurrentVersion\Run"

; 旧版 Tauri（v0.0.4 及更早）的安装位置 / 卸载登记 / WebView 数据目录
!define OLD_TAURI_DIR       "$LOCALAPPDATA\Zwico"
!define OLD_TAURI_UNINST_ID "Software\Microsoft\Windows\CurrentVersion\Uninstall\dev.qoder.rsicon"
!define OLD_WEBVIEW_DATA    "$LOCALAPPDATA\dev.qoder.rsicon"

!ifndef APP_VERSION
    !define APP_VERSION "0.0.5"
!endif
!ifndef APP_VERSION4
    !define APP_VERSION4 "${APP_VERSION}.0"
!endif
!ifndef ICON_FILE
    !define ICON_FILE "..\src\assets\windows\zwico.ico"
!endif

!ifndef STAGE_DIR
    !error "STAGE_DIR is not defined"
!endif
!ifndef OUT_FILE
    !define OUT_FILE "..\target\installer\${APP_NAME}_${APP_VERSION}_x64-setup.exe"
!endif

Name "${APP_NAME} ${APP_VERSION}"
OutFile "${OUT_FILE}"
InstallDir "$LOCALAPPDATA\Programs\${APP_NAME}"
InstallDirRegKey HKCU "${UNINST_KEY}" "InstallLocation"
RequestExecutionLevel user
SetCompressor /SOLID lzma
SetCompressorDictSize 64

VIProductVersion "${APP_VERSION4}"
VIAddVersionKey /LANG=2052 "ProductName"     "${APP_NAME}"
VIAddVersionKey /LANG=2052 "FileDescription" "${APP_NAME} 安装程序"
VIAddVersionKey /LANG=2052 "FileVersion"     "${APP_VERSION}"
VIAddVersionKey /LANG=2052 "ProductVersion"  "${APP_VERSION}"
VIAddVersionKey /LANG=2052 "LegalCopyright"  "© ${APP_PUBLISHER}"
VIAddVersionKey /LANG=2052 "CompanyName"     "${APP_PUBLISHER}"
VIAddVersionKey /LANG=1033 "ProductName"     "${APP_NAME}"
VIAddVersionKey /LANG=1033 "FileDescription" "${APP_NAME} Setup"
VIAddVersionKey /LANG=1033 "FileVersion"     "${APP_VERSION}"
VIAddVersionKey /LANG=1033 "ProductVersion"  "${APP_VERSION}"
VIAddVersionKey /LANG=1033 "LegalCopyright"  "© ${APP_PUBLISHER}"
VIAddVersionKey /LANG=1033 "CompanyName"     "${APP_PUBLISHER}"

!define MUI_ICON   "${ICON_FILE}"
!define MUI_UNICON "${ICON_FILE}"
!define MUI_ABORTWARNING
!define MUI_FINISHPAGE_RUN "$INSTDIR\${APP_EXE}"
!define MUI_FINISHPAGE_RUN_TEXT "$(FINISH_RUN_TEXT)"
!define MUI_FINISHPAGE_LINK "$(FINISH_LINK_TEXT)"
!define MUI_FINISHPAGE_LINK_LOCATION "${APP_URL}"

!insertmacro MUI_PAGE_DIRECTORY
!insertmacro MUI_PAGE_INSTFILES
!insertmacro MUI_PAGE_FINISH

!insertmacro MUI_UNPAGE_CONFIRM
!insertmacro MUI_UNPAGE_INSTFILES

!insertmacro MUI_LANGUAGE "SimpChinese"
!insertmacro MUI_LANGUAGE "English"

LangString FINISH_RUN_TEXT ${LANG_SIMPCHINESE} "运行 ${APP_NAME}"
LangString FINISH_RUN_TEXT ${LANG_ENGLISH} "Run ${APP_NAME}"
LangString FINISH_LINK_TEXT ${LANG_SIMPCHINESE} "GitHub 项目主页"
LangString FINISH_LINK_TEXT ${LANG_ENGLISH} "GitHub project page"
LangString SEC_INSTALL ${LANG_SIMPCHINESE} "安装 ${APP_NAME}"
LangString SEC_INSTALL ${LANG_ENGLISH} "Install ${APP_NAME}"
LangString UNINST_KEEP_DATA ${LANG_SIMPCHINESE} "界面配置与撤销记录保留在：$\r$\n$APPDATA\dev.qoder.rsicon$\r$\n$\r$\n需要彻底删除时请手动删除该文件夹。"
LangString UNINST_KEEP_DATA ${LANG_ENGLISH} "Your settings and undo record remain in:$\r$\n$APPDATA\dev.qoder.rsicon$\r$\n$\r$\nDelete that folder manually to remove them."

; 按系统界面语言自动选择安装程序语言（主语言为中文 → 中文，否则英文）
Function SelectLanguage
    System::Call 'kernel32::GetUserDefaultUILanguage() i.R0'
    IntOp $R0 $R0 & 0x3FF
    StrCmp $R0 4 0 not_chinese
    StrCpy $LANGUAGE ${LANG_SIMPCHINESE}
    Goto done
not_chinese:
    StrCpy $LANGUAGE ${LANG_ENGLISH}
done:
FunctionEnd

Function .onInit
    SetShellVarContext current
    Call SelectLanguage
FunctionEnd

Function un.onInit
    SetShellVarContext current
    Call un.SelectLanguage
FunctionEnd

Function un.SelectLanguage
    System::Call 'kernel32::GetUserDefaultUILanguage() i.R0'
    IntOp $R0 $R0 & 0x3FF
    StrCmp $R0 4 0 not_chinese
    StrCpy $LANGUAGE ${LANG_SIMPCHINESE}
    Goto done
not_chinese:
    StrCpy $LANGUAGE ${LANG_ENGLISH}
done:
FunctionEnd

; 结束运行中的本应用（关窗即隐藏到托盘常驻，覆盖安装时旧实例通常还在运行）
Function KillRunning
    DetailPrint "Stopping running ${APP_NAME} instances..."
    nsExec::Exec 'taskkill /F /T /IM "${APP_EXE}"'
    nsExec::Exec 'taskkill /F /T /IM "zed-file-assoc-gui.exe"'
    Sleep 800
FunctionEnd

Function un.KillRunning
    DetailPrint "Stopping running ${APP_NAME} instances..."
    nsExec::Exec 'taskkill /F /T /IM "${APP_EXE}"'
    nsExec::Exec 'taskkill /F /T /IM "zed-file-assoc-gui.exe"'
    Sleep 800
FunctionEnd

; 从旧版 Tauri 安装升级：清掉旧程序目录、旧卸载登记、旧 WebView 数据与旧开始菜单链接。
; 新安装稍后会在同一卸载键名下重写自己的登记；%APPDATA%\dev.qoder.rsicon 配置保留。
Function RemoveOldTauri
    ; 旧卸载登记（identifier 键）里记录的自定义安装目录
    ReadRegStr $0 HKCU "${OLD_TAURI_UNINST_ID}" "InstallLocation"
    Call CleanOldDir
    ; Tauri 每用户默认安装目录
    StrCpy $0 "${OLD_TAURI_DIR}"
    Call CleanOldDir
    ; 旧 WebView2 数据（旧版保存在 LocalAppData；新版只使用 %APPDATA%\dev.qoder.rsicon）
    RMDir /r "${OLD_WEBVIEW_DATA}"
    ; 旧版直接放在开始菜单 Programs 根下的快捷方式
    Delete "$SMPROGRAMS\${APP_NAME}.lnk"
    DeleteRegKey HKCU "${OLD_TAURI_UNINST_ID}"
FunctionEnd

; $0 = 待清理的旧目录：只删确实含有旧程序 exe 的目录，且绝不删本次安装目录
Function CleanOldDir
    StrCmp $0 "" clean_done
    StrCmp $0 "$INSTDIR" clean_done
    IfFileExists "$0\${APP_EXE}" 0 clean_check_legacy
    Goto clean_do
clean_check_legacy:
    IfFileExists "$0\zed-file-assoc-gui.exe" 0 clean_done
clean_do:
    DetailPrint "Removing previous installation: $0"
    RMDir /r "$0"
clean_done:
FunctionEnd

Section "$(SEC_INSTALL)"
    Call KillRunning
    Call RemoveOldTauri

    SetOutPath "$INSTDIR"
    SetOverwrite on
    File "${STAGE_DIR}\${APP_EXE}"

    WriteUninstaller "$INSTDIR\Uninstall.exe"

    CreateDirectory "$SMPROGRAMS\${APP_NAME}"
    CreateShortCut "$SMPROGRAMS\${APP_NAME}\${APP_NAME}.lnk" "$INSTDIR\${APP_EXE}"
    CreateShortCut "$SMPROGRAMS\${APP_NAME}\卸载 ${APP_NAME}.lnk" "$INSTDIR\Uninstall.exe"
    CreateShortCut "$DESKTOP\${APP_NAME}.lnk" "$INSTDIR\${APP_EXE}"

    ; 若用户此前开启过开机自启动（旧安装或升级前指向旧路径），改为指向新安装路径
    ReadRegStr $1 HKCU "${RUN_KEY}" "${APP_NAME}"
    StrCmp $1 "" run_done
    WriteRegStr HKCU "${RUN_KEY}" "${APP_NAME}" "$\"$INSTDIR\${APP_EXE}$\""
run_done:

    WriteRegStr   HKCU "${UNINST_KEY}" "DisplayName"     "${APP_NAME}"
    WriteRegStr   HKCU "${UNINST_KEY}" "DisplayVersion"  "${APP_VERSION}"
    WriteRegStr   HKCU "${UNINST_KEY}" "Publisher"       "${APP_PUBLISHER}"
    WriteRegStr   HKCU "${UNINST_KEY}" "DisplayIcon"     "$INSTDIR\${APP_EXE}"
    WriteRegStr   HKCU "${UNINST_KEY}" "InstallLocation" "$INSTDIR"
    WriteRegStr   HKCU "${UNINST_KEY}" "URLInfoAbout"    "${APP_URL}"
    WriteRegStr   HKCU "${UNINST_KEY}" "UninstallString" "$\"$INSTDIR\Uninstall.exe$\""
    WriteRegStr   HKCU "${UNINST_KEY}" "QuietUninstallString" "$\"$INSTDIR\Uninstall.exe$\" /S"
    WriteRegDWORD HKCU "${UNINST_KEY}" "NoModify" 1
    WriteRegDWORD HKCU "${UNINST_KEY}" "NoRepair" 1

    ${GetSize} "$INSTDIR" "/S=0K" $0 $1 $2
    IntFmt $0 "0x%08X" $0
    WriteRegDWORD HKCU "${UNINST_KEY}" "EstimatedSize" "$0"
SectionEnd

Section "Uninstall"
    Call un.KillRunning

    Delete "$INSTDIR\${APP_EXE}"
    Delete "$INSTDIR\Uninstall.exe"

    Delete "$SMPROGRAMS\${APP_NAME}\${APP_NAME}.lnk"
    Delete "$SMPROGRAMS\${APP_NAME}\卸载 ${APP_NAME}.lnk"
    RMDir  "$SMPROGRAMS\${APP_NAME}"
    Delete "$SMPROGRAMS\${APP_NAME}.lnk"
    Delete "$DESKTOP\${APP_NAME}.lnk"

    DeleteRegKey HKCU "${UNINST_KEY}"
    DeleteRegValue HKCU "${RUN_KEY}" "${APP_NAME}"

    ; %APPDATA%\dev.qoder.rsicon（界面配置 / 撤销记录 / 图标缓存）属于用户数据，保留
    RMDir "$INSTDIR"

    IfSilent un_silent_done
    MessageBox MB_ICONINFORMATION|MB_OK "$(UNINST_KEEP_DATA)"
un_silent_done:
SectionEnd
