# WHITEHOST TTS

Програма для стрімерів на Windows 10/11: чат, українське озвучування, події та модерація.

## Розробка

Потрібні Rust (stable), Node.js 22 і на Windows компоненти Visual C++ Build Tools.

```
npm install
npm run assets   # голос і ONNX Runtime, один раз
npm run dev      # запуск
npm test         # тести інтерфейсу
cargo test       # тести ядра
npm run build    # інсталятор: target/release/bundle/nsis
```

## Структура

- `backend` — ядро: шина подій, налаштування, SQLite, вимірювання ресурсів
- `desktop` — Tauri: вікно, трей, автозапуск, команди
- `platform-integrations/twitch` — вхід, чат, події та модерація Twitch
- `platform-integrations/youtube` — вхід Google, чат, події та модерація YouTube
- `tts` — локальне українське озвучування: правила, нормалізація, синтез, черга
- `access` — доступ за інвайт-кодом
- `server` — сервер інвайт-кодів на Cloudflare, [інструкція](server/README.md)
- `frontend` — інтерфейс на React
- `database` — міграції

Журнали лежать у `%LOCALAPPDATA%\app.whitehost.tts\logs`.
