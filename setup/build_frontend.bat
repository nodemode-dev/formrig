@echo off
setlocal
cd /d "%~dp0..\frontend"
if not exist node_modules call npm ci
call npm run build || exit /b 1
echo [formrig] built frontend\dist
