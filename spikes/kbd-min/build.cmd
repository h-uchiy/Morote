@echo off
rem 実機検証（spike）: 検証用レイアウト DLL をビルドする。管理者権限は要らない。
rem このファイルは cmd.exe が読めるよう Shift_JIS（CP932）で保存している。
setlocal
cd /d "%~dp0"
python gen_tables.py ..\results\kbd106.txt > kbdkspk_tables.h || exit /b 1
set "VSWHERE=%ProgramFiles(x86)%\Microsoft Visual Studio\Installer\vswhere.exe"
"%VSWHERE%" -all -products * -prerelease -latest -property installationPath > out_vspath.txt || exit /b 1
set /p VSPATH=<out_vspath.txt
del out_vspath.txt
call "%VSPATH%\VC\Auxiliary\Build\vcvars64.bat" >nul || exit /b 1
if not exist out mkdir out
cl /nologo /utf-8 /c /O1 /GS- /Zl /W4 /WX /Foout\kbdkspk.obj kbdkspk.c || exit /b 1
rc /nologo /fo out\kbdkspk.res kbdkspk.rc || exit /b 1
link /nologo /DLL /NOENTRY /NODEFAULTLIB /MACHINE:X64 /SUBSYSTEM:NATIVE /DEF:kbdkspk.def /MERGE:.edata=.data /MERGE:.rdata=.data /MERGE:.text=.data /MERGE:.bss=.data /SECTION:.data,re /OUT:out\kbdkspk.dll out\kbdkspk.obj out\kbdkspk.res || exit /b 1
echo built: %~dp0out\kbdkspk.dll
