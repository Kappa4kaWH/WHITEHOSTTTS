# Сервер інвайт-кодів

Cloudflare Worker, якому вистачає безкоштовного плану. Сторінка власника відкривається за адресою сервера.

## Запуск

1. У [панелі Cloudflare](https://dash.cloudflare.com/) відкрийте **Workers & Pages → Create application → GitHub** і виберіть цей репозиторій.
2. Назва проєкту: `whitehost-tts`. Root directory: `server`. Build command: порожньо. Deploy command: `npx wrangler deploy`.
3. Натисніть **Save and Deploy**.
4. У налаштуваннях Worker, розділ **Variables and Secrets**, додайте `ADMIN_PASSWORD` з типом **Secret**: ваш пароль, щонайменше 12 символів. Не зберігайте його в репозиторії.
5. Адресу `https://whitehost-tts.….workers.dev` впишіть у `INVITE_SERVER` у `desktop/src/state.rs` і зберіть програму.

## Ключі Google для YouTube

Програма отримує їх із сервера лише з дійсним доступом, у коді та інсталяторі їх немає.

1. У [Google Cloud](https://console.cloud.google.com/) створіть проєкт і ввімкніть **YouTube Data API v3**.
2. У **Google Auth Platform** заповніть назву й пошту, Audience: **External**. У **Branding** вкажіть сторінки сервера: домашню `/about` і політику приватності `/privacy`. Натисніть **Publish app**, щоб стан став **In production**. У стані Testing вхід діє лише 7 днів.
3. У **Clients** створіть клієнт типу **Desktop app**.
4. Його Client ID і Client secret додайте в Cloudflare як `GOOGLE_CLIENT_ID` і `GOOGLE_CLIENT_SECRET`, обидва з типом **Secret**.

Без перевірки Google програмою можуть користуватися до 100 людей, під час входу вони бачать попередження. Ліміт YouTube: 10 000 одиниць на добу на всіх, приблизно 5–10 годин читання чату.

## Як це працює

- Код діє один раз. Після активації комп'ютер отримує власний ключ, що лежить у Диспетчері облікових даних Windows.
- Сервер зберігає лише хеші кодів і ключів та ім'я, яке ввів власник.
- Програма перевіряє доступ під час запуску та кожні 30 хвилин. Без зв'язку із сервером вона працює ще 3 доби.
- Після 10 неправильних паролів за 15 хвилин адреса тимчасово блокується.

Тести: `npm test -w server`.
