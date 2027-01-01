@echo off
cd /d "%~dp0"
echo Login Cloudflare (browser akan terbuka)...
call npx --yes wrangler login
call npx --yes wrangler deploy
echo.
echo Salin alamat https://....workers.dev di atas ke Henosis.
pause
