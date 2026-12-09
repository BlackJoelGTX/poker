@echo off
cd /d "%~dp0"
call "%~dp0build.bat"
if errorlevel 1 exit /b 1
set "FXLIB=%~dp0javafx-sdk-23.0.2\lib"
java --module-path "%FXLIB%" --add-modules javafx.controls -cp out client.PokerClient
pause
