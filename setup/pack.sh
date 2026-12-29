#!/bin/sh
# Packs SYNQ-Setup.exe out of what has been built, and SYNQ-Setup.zip with it inside. NSIS 3.09 or later is needed.
set -e
cd "$(dirname "$0")"
makensis -V2 -INPUTCHARSET UTF8 -DAPP=synq -DVERSION=2.1.1 -DICON=../res/icon.ico -DLIST=files.nsh -DOUT=../SYNQ-Setup.exe setup.nsi
cd ..
python3 -c "import zipfile; zipfile.ZipFile('SYNQ-Setup.zip', 'w', zipfile.ZIP_DEFLATED).write('SYNQ-Setup.exe')"
ls -l SYNQ-Setup.exe SYNQ-Setup.zip
