# Stream Assistant

Програма для стрімерів на Windows 10/11: чат, українське озвучування, події та модерація.

## Розробка

Потрібні Rust (stable), Node.js 22 і на Windows компоненти Visual C++ Build Tools.

```
npm install
npm run dev      # запуск
npm test         # тести інтерфейсу
cargo test       # тести ядра
npm run build    # інсталятор: target/release/bundle/nsis
```

## Структура

- `backend` — ядро: шина подій, налаштування, SQLite, вимірювання ресурсів
- `desktop` — Tauri: вікно, трей, автозапуск, команди
- `frontend` — інтерфейс на React
- `database` — міграції

Журнали лежать у `%LOCALAPPDATA%\app.streamassistant.desktop\logs`.
