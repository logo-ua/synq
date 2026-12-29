; SYNQ, a quick connection for AirPods; lives next to the clock
!define NAME "SYNQ"
!define EXE "synq.exe"
!define FOLDER "$LOCALAPPDATA\Programs\SYNQ"
!define KEY "SYNQ"
!define ID ""
!define POLITE "2.1.0"

; before version 2.1 it left when its window was closed
!macro SYNQ_CLOSE WINDOW
  ${For} $R0 1 50
    FindWindow $R1 "${WINDOW}"
    ${If} $R1 = 0
      ${ExitFor}
    ${EndIf}
    SendMessage $R1 ${WM_CLOSE} 0 0 /TIMEOUT=1000
    Sleep 100
  ${Next}
!macroend

; Version 1 was called Khvylia. Its uninstaller forgets everything, so what has been chosen is taken over first.
!macro BEFORE
  StrCpy $R4 ""
  ReadRegStr $R3 HKCU "${UNINSTALL}\Khvylia" "InstallLocation"
  ${If} $R3 != ""
  ${AndIf} ${FileExists} "$R3\uninstall.exe"
    StrCpy $Former 1
    !insertmacro STARTS "Khvylia" $R4
    ClearErrors
    ReadRegDWORD $0 HKCU "Software\Khvylia" "Auto"
    ${IfNot} ${Errors}
      WriteRegDWORD HKCU "Software\SYNQ" "Auto" $0
    ${EndIf}
    ReadRegStr $0 HKCU "Software\Khvylia" "Last"
    ${If} $0 != ""
      WriteRegStr HKCU "Software\SYNQ" "Last" $0
    ${EndIf}
    !insertmacro SYNQ_CLOSE "Khvylia"
    ExecWait '"$R3\uninstall.exe" /S _?=$R3'
    Delete "$R3\uninstall.exe"
    RMDir "$R3"
  ${EndIf}
  ${If} $Before != ""
    ${VersionCompare} $Before "${POLITE}" $0
    ${If} $0 = 2
      !insertmacro SYNQ_CLOSE "SYNQ"
    ${EndIf}
  ${EndIf}
!macroend

!macro AFTER
  ; it is of use only when it is there: it starts with Windows, unless that was switched off
  ${If} $Before == ""
  ${AndIf} $R4 != 0
    WriteRegStr HKCU "${RUN}" "SYNQ" '"$INSTDIR\${EXE}" --tray'
  ${EndIf}
  ${If} $R4 == 1
    WriteRegStr HKCU "${RUN}" "SYNQ" '"$INSTDIR\${EXE}" --tray'
  ${EndIf}
  gc::launch "$INSTDIR\${EXE}" "--hello" "" ""
  Pop $0
!macroend

!macro REMOVE
  !insertmacro FORGET_START "SYNQ"
  Delete "$LOCALAPPDATA\SYNQ\log.txt"
  RMDir "$LOCALAPPDATA\SYNQ"
!macroend
!macro FORGET
  DeleteRegKey HKCU "Software\SYNQ"
!macroend
