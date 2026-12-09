@echo off
cd /d "%~dp0"
call "%~dp0build.bat"
if errorlevel 1 exit /b 1
java -cp out PokerTests
pause
