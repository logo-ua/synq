; What the installer copies. A new file needs two lines here: one to copy it and one to delete it
!macro PUT_FILES
  SetOutPath "$INSTDIR"
  !insertmacro PUT "synq.exe" "..\target\x86_64-pc-windows-gnu\release\synq.exe" 70
  !insertmacro PUT "licenses.txt" "..\licenses.txt" 74
!macroend
!macro DROP_FILES
  !insertmacro DROP "$INSTDIR\synq.exe"
  !insertmacro DROP "$INSTDIR\licenses.txt"
!macroend
