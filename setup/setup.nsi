; The one installer of all the programs of Gamer Centre. What is seen of it is drawn by gc.dll (gc.cpp); here files are
; copied and Windows is told about the program. What differs between the programs is in apps/<name>.nsh.
;
;   makensis -DAPP=torq -DVERSION=2.1.0 -DICON=icon.ico -DLIST=files.nsh -DOUT=TORQ-Setup.exe [-DWEBVIEW_SETUP=…] setup.nsi
;
; LIST is written by pack.py: the files, one after another. In the command line of the finished installer:
;   /S           no window, everything stays as it was chosen before
;   /LANG=uk     the language: en, uk, ru, ro, he
;   /D=C:\…      another folder; the last one in the line
;   /FORGET      for uninstall.exe with /S: the settings go too

Unicode true
!include LogicLib.nsh
!include FileFunc.nsh
!include WordFunc.nsh
!include WinMessages.nsh
!include WinVer.nsh
!include x64.nsh

!define MAKER "Gamer Centre"
!define UNINSTALL "Software\Microsoft\Windows\CurrentVersion\Uninstall"
!define RUN "Software\Microsoft\Windows\CurrentVersion\Run"
!define APPROVED "Software\Microsoft\Windows\CurrentVersion\Explorer\StartupApproved\Run"

!include "apps\${APP}.nsh"
!include "${LIST}"

; a program for everybody lives in Program Files and asks for the administrator
!ifdef EVERYBODY
  !define ROOT HKLM
  RequestExecutionLevel admin
!else
  !define ROOT HKCU
  RequestExecutionLevel user
!endif

Name "${NAME}"
Caption "${NAME}"
UninstallCaption "${NAME}"
OutFile "${OUT}"
Icon "${ICON}"
UninstallIcon "${ICON}"
BrandingText " "
ManifestDPIAware true
ManifestSupportedOS Win10
SetCompressor /SOLID lzma
!ifdef HEAVY
  SetCompressorDictSize 64
!endif
!addplugindir /x86-unicode "."
ReserveFile "gc.dll" ; it is needed first

VIProductVersion "${VERSION}.0"
VIAddVersionKey /LANG=1033 "ProductName" "${NAME}"
VIAddVersionKey /LANG=1033 "FileDescription" "${NAME} Setup"
VIAddVersionKey /LANG=1033 "CompanyName" "${MAKER}"
VIAddVersionKey /LANG=1033 "FileVersion" "${VERSION}"
VIAddVersionKey /LANG=1033 "ProductVersion" "${VERSION}"
VIAddVersionKey /LANG=1033 "LegalCopyright" "© 2026 ${MAKER}"

Var Quiet    ; 1: nobody is looking
Var Lang     ; en, uk, ru, ro or he
Var Chosen   ; 1: the language was chosen now
Var Switch   ; the answer to the only question: a shortcut on the desktop, or forgetting the settings
Var Before   ; version that is there already, or nothing
Var Former   ; 1: the program is here under a name it had before
Var Starts   ; 1: that one started together with Windows
Var Linked   ; 1: that one had a shortcut on the desktop
Var Text

; ---------------------------------------------------------------- shared by both directions

!macro ONLY_ONE
  System::Call 'kernel32::CreateMutexW(p 0, i 0, w "GamerCentre.${NAME}.Setup") p .r1 ?e'
  Pop $0
  ${If} $0 = 183 ; ERROR_ALREADY_EXISTS
    FindWindow $1 "GamerCentreSetup"
    ${If} $1 <> 0
      System::Call 'user32::SetForegroundWindow(p r1)'
    ${EndIf}
    Quit
  ${EndIf}
!macroend

; $Quiet, $Lang; ours is the only window
!macro BEGIN
  StrCpy $Quiet 0
  ${If} ${Silent}
    StrCpy $Quiet 1
  ${EndIf}
  SetSilent silent
  SetRegView 64
  !ifdef EVERYBODY
    SetShellVarContext all
  !else
    SetShellVarContext current
  !endif

  ; what the program speaks now, or what was chosen in another of our installers
  ReadRegStr $Lang HKCU "Software\${MAKER}\${NAME}" "Language"
  !ifdef EVERYBODY
    ${If} $Lang == ""
      ReadRegStr $Lang HKLM "Software\${MAKER}\${NAME}" "Language"
    ${EndIf}
  !endif
  !ifdef NAME_BEFORE
    ${If} $Lang == ""
      ReadRegStr $Lang HKCU "Software\${MAKER}\${NAME_BEFORE}" "Language"
    ${EndIf}
  !endif
  ${If} $Lang == ""
    ReadRegStr $Lang HKCU "Software\${MAKER}" "Language"
  ${EndIf}
  ${If} $Lang == ""
    StrCpy $Lang "en"
  ${EndIf}
  StrCpy $Chosen 0
  ${GetParameters} $1
  ClearErrors
  ${GetOptions} $1 "/LANG=" $0
  ${IfNot} ${Errors}
    StrCpy $Lang $0 2
    StrCpy $Chosen 1
  ${EndIf}
  ${If} $Lang != "uk"
  ${AndIf} $Lang != "ru"
  ${AndIf} $Lang != "ro"
  ${AndIf} $Lang != "he"
    StrCpy $Lang "en"
  ${EndIf}
  !insertmacro ONLY_ONE
!macroend

; what went wrong; from the beginning, if somebody wants that
!macro FAIL WHY AGAIN
  ${If} $Quiet = 0
    gc::fail "${WHY}"
    Pop $0
    ${If} $0 == "again"
      Goto ${AGAIN}
    ${EndIf}
  ${EndIf}
  SetErrorLevel 2
  Quit
!macroend

; one file. Something may hold the old one for a moment longer: an antivirus, or Windows itself. $R7: 1 when one could not be written
!macro PUT FILE SOURCE STEP
  ${For} $R6 1 40
    ClearErrors
    File "/oname=${FILE}" "${SOURCE}"
    ${IfNot} ${Errors} ; asking also forgets the error
      ${ExitFor}
    ${EndIf}
    Sleep 100
  ${Next}
  ${If} $R6 > 40
    StrCpy $R7 1
  ${EndIf}
  gc::step ${STEP}
!macroend
!macro DROP FILE
  ${For} $R6 1 40
    Delete "${FILE}"
    ${IfNot} ${FileExists} "${FILE}"
      ${ExitFor}
    ${EndIf}
    Sleep 100
  ${Next}
!macroend

!macro WORD KEY
  gc::word "${KEY}" $Lang "${APP}"
  Pop $Text
!macroend

; "C:\…" without the quotes
!macro BARE VAR
  StrCpy $0 ${VAR} 1
  ${If} $0 == '"'
    StrCpy ${VAR} ${VAR} -1 1
  ${EndIf}
!macroend

; the entry KEY in the list of programs, if nothing has been found yet
!macro LOOK_FOR KEY
  ${If} $R0 == ""
    ReadRegStr $R0 ${ROOT} "${UNINSTALL}\${KEY}" "InstallLocation"
    ${If} $R0 != ""
      ReadRegStr $Before ${ROOT} "${UNINSTALL}\${KEY}" "DisplayVersion"
    ${EndIf}
  ${EndIf}
!macroend

!macro FORGET_KEY KEY
  DeleteRegKey ${ROOT} "${UNINSTALL}\${KEY}"
!macroend

; the language that was chosen when the program had another name
!macro MOVE_LANGUAGE WHERE
  ReadRegStr $0 ${WHERE} "Software\${MAKER}\${NAME_BEFORE}" "Language"
  ${If} $0 != ""
    ReadRegStr $1 ${WHERE} "Software\${MAKER}\${NAME}" "Language"
    ${If} $1 == ""
      WriteRegStr ${WHERE} "Software\${MAKER}\${NAME}" "Language" $0
    ${EndIf}
  ${EndIf}
  DeleteRegKey ${WHERE} "Software\${MAKER}\${NAME_BEFORE}"
!macroend

!macro TELL_WINDOWS
  System::Call 'shell32::SHChangeNotify(i 0x08000000, i 0, p 0, p 0)'
!macroend

; the entry NAME of the start with Windows: 1 when it is there and not switched off in the Task Manager
!macro STARTS ENTRY VAR
  StrCpy ${VAR} 0
  ReadRegStr $0 HKCU "${RUN}" "${ENTRY}"
  ${If} $0 != ""
    StrCpy ${VAR} 1
    System::Call 'advapi32::RegGetValueW(p 0x80000001, w "${APPROVED}", w "${ENTRY}", i 8, p 0, @ r1, *i 64) i .r0'
    ${If} $0 = 0
      System::Call '*$1(&i1 .r0)'
      IntOp $0 $0 & 1
      ${If} $0 = 1
        StrCpy ${VAR} 0
      ${EndIf}
    ${EndIf}
  ${EndIf}
!macroend

!macro FORGET_START ENTRY
  DeleteRegValue HKCU "${RUN}" "${ENTRY}"
  DeleteRegValue HKCU "${APPROVED}" "${ENTRY}"
!macroend

; ---------------------------------------------------------------- putting it in place

Function .onInit
  !insertmacro BEGIN

  ; an update goes where the program is
  StrCpy $Before ""
  StrCpy $R0 ""
  !insertmacro LOOK_FOR "${KEY}"
  !ifmacrodef KEYS_BEFORE
    !insertmacro KEYS_BEFORE LOOK_FOR
  !endif
  !insertmacro BARE $R0
  ${If} $R0 != ""
  ${AndIf} ${FileExists} "$R0\${EXE}"
    ${If} $Before == ""
      StrCpy $Before "0"
    ${EndIf}
    StrCpy $INSTDIR $R0
  ${Else}
    StrCpy $Before ""
    ${If} $INSTDIR == "" ; there was no /D=
      StrCpy $INSTDIR "${FOLDER}"
    ${EndIf}
  ${EndIf}

  ; or it is here under another name, and in another folder: that one gives way to this one
  StrCpy $Former 0
  StrCpy $Starts 0
  StrCpy $Linked 0
  !ifmacrodef FORMERS
    !insertmacro FORMERS LOOK_FORMER
  !endif

  StrCpy $Switch 1
  ${If} $Quiet = 0
    StrCpy $1 "app=${APP}|version=${VERSION}|lang=$Lang|mode=install"
    ${If} $Before != ""
    ${OrIf} $Former = 1
      StrCpy $1 "app=${APP}|version=${VERSION}|lang=$Lang|mode=update"
    !ifdef DESKTOP
    ${Else}
      StrCpy $1 "$1|desktop=1"
    !endif
    ${EndIf}
    gc::start $1
    Pop $0
    Pop $Lang
    Pop $Switch
    ${If} $0 != "go"
      Quit
    ${EndIf}
    StrCpy $Chosen 1
  ${EndIf}
FunctionEnd

!ifdef WEBVIEW
!define ENGINE "{F3017226-FE2A-4295-8BDF-00C3A9A7E4C5}"
; The engine the window is drawn with. Windows 10 and 11 have it, as a rule.
Function Engine
  begin:
  ReadRegStr $R1 HKLM "SOFTWARE\WOW6432Node\Microsoft\EdgeUpdate\Clients\${ENGINE}" "pv"
  ${If} $R1 == ""
    ReadRegStr $R1 HKCU "SOFTWARE\Microsoft\EdgeUpdate\Clients\${ENGINE}" "pv"
  ${EndIf}
  ${If} $R1 == ""
  ${OrIf} $R1 == "0.0.0.0"
    gc::busy
    File "/oname=$PLUGINSDIR\webview.exe" "${WEBVIEW_SETUP}"
    ClearErrors
    ExecWait '"$PLUGINSDIR\webview.exe" /silent /install' $0
    ${If} ${Errors}
    ${OrIf} $0 <> 0
      !insertmacro FAIL "webview" begin
    ${EndIf}
  ${Else}
    ; an old one is brought up to date by the updater of Edge; if that fails, the program says what it misses
    ${VersionCompare} "125.0.0.0" $R1 $0
    ${If} $0 = 1
      ReadRegStr $R1 HKLM "SOFTWARE\WOW6432Node\Microsoft\EdgeUpdate" "path"
      ${If} $R1 == ""
        ReadRegStr $R1 HKCU "SOFTWARE\Microsoft\EdgeUpdate" "path"
      ${EndIf}
      ${If} $R1 != ""
        gc::busy
        ExecWait '"$R1" /install appguid=${ENGINE}&needsadmin=true' $0
      ${EndIf}
    ${EndIf}
  ${EndIf}
FunctionEnd
!endif

Section
  again:
  ${IfNot} ${AtLeastWin10}
  ${OrIfNot} ${RunningX64}
    !insertmacro FAIL "need" again
  ${EndIf}
  gc::step 2
  !ifdef WEBVIEW
    Call Engine
  !endif
  gc::step 5

  ; what runs has to leave
  !insertmacro BEFORE
  StrCpy $R2 0
  ${If} $Before != ""
    ${VersionCompare} $Before "${POLITE}" $0 ; from this version on it leaves when it is asked to
    ${If} $0 <> 2
      StrCpy $R2 1
    ${EndIf}
    gc::stop "$INSTDIR\${EXE}" $R2
    Pop $0
  ${EndIf}
  gc::step 12

  ; the files
  StrCpy $R7 0
  SetOverwrite try
  !insertmacro PUT_FILES
  ${If} $R7 = 1
    !insertmacro FAIL "files" again
  ${EndIf}
  SetOutPath "$INSTDIR"
  WriteUninstaller "$INSTDIR\uninstall.exe"
  gc::step 74

  ; the language comes first: the program may be asked to do something in it. Without a word of it in the registry a program
  ; that has settings from before goes on in the language it had, so an update nobody looks at writes nothing
  ${If} $Before == ""
  ${AndIf} $Former = 0
  ${OrIf} $Chosen = 1
    WriteRegStr HKCU "Software\${MAKER}\${NAME}" "Language" $Lang
    !ifdef EVERYBODY
      WriteRegStr HKLM "Software\${MAKER}\${NAME}" "Language" $Lang
    !endif
  ${EndIf}
  ${If} $Chosen = 1
    WriteRegStr HKCU "Software\${MAKER}" "Language" $Lang ; the next of our installers begins with it
  ${EndIf}

  !ifdef NAME_BEFORE
    !insertmacro MOVE_LANGUAGE HKCU
    !ifdef EVERYBODY
      !insertmacro MOVE_LANGUAGE HKLM
    !endif
  !endif

  ; the list of programs in the settings of Windows
  !ifmacrodef KEYS_BEFORE
    !insertmacro KEYS_BEFORE FORGET_KEY
  !endif
  WriteRegStr ${ROOT} "${UNINSTALL}\${KEY}" "DisplayName" "${NAME}"
  WriteRegStr ${ROOT} "${UNINSTALL}\${KEY}" "DisplayVersion" "${VERSION}"
  WriteRegStr ${ROOT} "${UNINSTALL}\${KEY}" "DisplayIcon" "$INSTDIR\${EXE},0"
  WriteRegStr ${ROOT} "${UNINSTALL}\${KEY}" "Publisher" "${MAKER}"
  WriteRegStr ${ROOT} "${UNINSTALL}\${KEY}" "InstallLocation" "$INSTDIR"
  WriteRegStr ${ROOT} "${UNINSTALL}\${KEY}" "UninstallString" '"$INSTDIR\uninstall.exe"'
  WriteRegStr ${ROOT} "${UNINSTALL}\${KEY}" "QuietUninstallString" '"$INSTDIR\uninstall.exe" /S'
  WriteRegStr ${ROOT} "${UNINSTALL}\${KEY}" "URLInfoAbout" "https://logo.ua"
  WriteRegStr ${ROOT} "${UNINSTALL}\${KEY}" "HelpLink" "https://t.me/Gamer_Centre"
  WriteRegDWORD ${ROOT} "${UNINSTALL}\${KEY}" "NoModify" 1
  WriteRegDWORD ${ROOT} "${UNINSTALL}\${KEY}" "NoRepair" 1
  SectionGetSize 0 $0
  WriteRegDWORD ${ROOT} "${UNINSTALL}\${KEY}" "EstimatedSize" $0
  DeleteRegValue ${ROOT} "${UNINSTALL}\${KEY}" "MainBinaryName"

  ; shortcuts
  !insertmacro WORD "tagline"
  !ifndef OWN_LINK
    gc::link "$SMPROGRAMS\${NAME}.lnk" "$INSTDIR\${EXE}" $Text "${ID}"
  !endif
  !ifdef DESKTOP
    ${If} $Former = 1
      StrCpy $Switch $Linked
    ${EndIf}
    ${If} $Before == ""
    ${AndIf} $Switch = 1
    ${OrIf} ${FileExists} "$DESKTOP\${NAME}.lnk"
      gc::link "$DESKTOP\${NAME}.lnk" "$INSTDIR\${EXE}" $Text "${ID}"
    ${EndIf}
  !endif
  gc::step 80

  !insertmacro AFTER

  ${If} $Quiet = 0
    gc::done
    Pop $0
    ${If} $0 == "open"
      gc::launch "$INSTDIR\${EXE}" "" "" ""
      Pop $0
    ${EndIf}
  ${EndIf}
SectionEnd

; ---------------------------------------------------------------- taking it away

Function un.onInit
  !insertmacro BEGIN
  StrCpy $Switch 0
  ${GetParameters} $1
  ClearErrors
  ${GetOptions} $1 "/FORGET" $0
  ${IfNot} ${Errors}
    StrCpy $Switch 1
  ${EndIf}
  ${If} $Quiet = 0
    gc::start "app=${APP}|version=${VERSION}|lang=$Lang|mode=remove|forget=$Switch"
    Pop $0
    Pop $Lang
    Pop $Switch
    ${If} $0 != "go"
      Quit
    ${EndIf}
  ${EndIf}
FunctionEnd

Section Uninstall
  gc::step 5
  gc::stop "$INSTDIR\${EXE}" 1
  Pop $0
  gc::step 30
  !insertmacro REMOVE
  gc::step 60

  !insertmacro DROP_FILES
  Delete "$INSTDIR\uninstall.exe"
  SetOutPath "$TEMP" ; or the folder would be held by us
  RMDir "$INSTDIR"
  Delete "$SMPROGRAMS\${NAME}.lnk"
  Delete "$DESKTOP\${NAME}.lnk"
  DeleteRegKey ${ROOT} "${UNINSTALL}\${KEY}"
  gc::step 90

  ${If} $Switch = 1
    !insertmacro FORGET
    !ifdef DATA
      SetShellVarContext current
      RMDir /r "$APPDATA\${DATA}"
      RMDir /r "$LOCALAPPDATA\${DATA}"
    !endif
    DeleteRegKey HKCU "Software\${MAKER}\${NAME}"
    DeleteRegKey /ifnosubkeys HKCU "Software\${MAKER}" ; the last of them
    !ifdef EVERYBODY
      DeleteRegKey HKLM "Software\${MAKER}\${NAME}"
      DeleteRegKey /ifnosubkeys HKLM "Software\${MAKER}"
    !endif
  ${EndIf}

  ${If} $Quiet = 0
    gc::done
    Pop $0
  ${EndIf}
SectionEnd
