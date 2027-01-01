/** Публічні сторінки, яких вимагає Google для входу через YouTube. */

const document = (title: string, body: string) => `<!doctype html>
<html lang="uk">
<head>
<meta charset="utf-8"><meta name="viewport" content="width=device-width"><meta name="robots" content="noindex">
<title>${title}</title>
<style>
:root { color-scheme: dark; font: 16px/1.6 "Segoe UI", system-ui, sans-serif; background: #0e1116; color: #e8ebf0; }
body { margin: 0 auto; max-width: 680px; padding: 40px 20px; }
h1 { font-size: 24px; } h2 { font-size: 18px; margin-top: 28px; }
a { color: #f2b33d; }
</style>
</head>
<body>${body}</body>
</html>`;

const about = document("WHITEHOST TTS", `
<h1>WHITEHOST TTS</h1>
<p>Програма для Windows, яка допомагає стримерам: показує чат Twitch і YouTube в одному вікні, озвучує повідомлення українською та дає змогу модерувати чат.</p>
<p>Це приватний проєкт для власника та його друзів. Для роботи потрібен інвайт-код.</p>
<p><a href="/privacy">Політика приватності</a></p>`);

const privacy = document("Політика приватності WHITEHOST TTS", `
<h1>Політика приватності WHITEHOST TTS</h1>
<p>Чинна з 1 січня 2027 року.</p>
<h2>Дані YouTube</h2>
<p>Після входу через Google програма читає назву вашого каналу, ваші трансляції, їхній чат і події. Вона надсилає повідомлення, видаляє їх і блокує глядачів лише за вашою командою.</p>
<p>Ці дані надходять з YouTube просто на ваш комп'ютер. Сервер WHITEHOST TTS їх не отримує. Ми їх не продаємо, не передаємо іншим і не використовуємо для реклами.</p>
<h2>Що зберігається на вашому комп'ютері</h2>
<p>Ключ входу Google лежить у Диспетчері облікових даних Windows. Налаштування та імена глядачів, які ви задали для озвучування, лежать у базі програми. Повідомлення чату після закриття програми не зберігаються.</p>
<h2>Що зберігає сервер</h2>
<p>Для інвайт-кодів: ім'я, яке вписав власник, хеші коду й ключа доступу, час активації та останньої перевірки. Сервер працює на Cloudflare, який може вести технічні журнали запитів.</p>
<h2>Як видалити дані</h2>
<p>Вийдіть з YouTube у програмі: вона видалить ключ і попросить Google його скасувати. Доступ також можна забрати на сторінці <a href="https://myaccount.google.com/permissions">дозволів Google</a>. Щоб видалити запис про інвайт-код, напишіть власнику на пошту, указану на сторінці входу Google.</p>
<h2>Правила Google і YouTube</h2>
<p>Програма користується YouTube API Services. Діють <a href="https://www.youtube.com/t/terms">Умови використання YouTube</a> та <a href="https://policies.google.com/privacy">Політика приватності Google</a>. Використання даних, отриманих через Google API, відповідає <a href="https://developers.google.com/terms/api-services-user-data-policy">Google API Services User Data Policy</a>, зокрема вимогам Limited Use.</p>`);

const show = (html: string) =>
  new Response(html, {
    headers: {
      "Content-Type": "text/html; charset=utf-8",
      "X-Content-Type-Options": "nosniff",
      "Content-Security-Policy": "default-src 'none'; style-src 'unsafe-inline'; base-uri 'none'; frame-ancestors 'none'",
    },
  });

export const aboutPage = () => show(about);
export const privacyPage = () => show(privacy);
