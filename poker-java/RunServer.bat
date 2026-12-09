@echo off
cd /d "%~dp0"
call "%~dp0build.bat"
if errorlevel 1 exit /b 1
java -Dfile.encoding=UTF-8 -cp out server.PokerServer
pause
