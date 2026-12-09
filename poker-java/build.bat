@echo off
setlocal
cd /d "%~dp0"
set "FXLIB=%~dp0javafx-sdk-23.0.2\lib"
if not exist "%FXLIB%" (
  echo No se encuentra JavaFX en: %FXLIB%
  exit /b 1
)
if not exist out mkdir out
javac -encoding UTF-8 --module-path "%FXLIB%" --add-modules javafx.controls -d out src\model\*.java src\engine\*.java src\server\*.java src\client\*.java src\demo\*.java tests\*.java
if errorlevel 1 (
  echo Compilacion fallida.
  exit /b 1
)
echo Compilacion correcta.
