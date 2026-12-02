---
layout: default
title: خوادم الويب وHTTP
lang: ar
slug: 08-web
---

# 8. خوادم الويب وHTTP

## خادم ويب في أسطر قليلة

```elomar
use std.server

fn handle(req: HttpRequest) -> HttpResponse {
    return match req.path {
        "/" => server.html(200, "<h1 dir=\"rtl\">أهلًا وسهلًا</h1>")
        "/hello" => server.text(200, "مرحبًا يا {req.query.get_or("name", "ضيف")}!")
        "/api/status" => server.json(200, { ok: true, version: "1.0" })
        _ => server.text(404, "غير موجود: {req.path}")
    }
}

fn main() {
    print("افتح http://127.0.0.1:8080")
    match server.serve("127.0.0.1:8080", handle) {
        Ok(_) => {}
        Err(e) => print("تعذر التشغيل: {e.message()}")
    }
}
```

واسمح بالعنوان في `elomar.toml`:

```toml
[permissions]
listen = ["127.0.0.1:8080"]
```

شغّله ثم افتح `http://127.0.0.1:8080/hello?name=لينا` في المتصفح. العنوان `127.0.0.1`
يقبل الاتصالات من جهازك فقط؛ واستخدم `0.0.0.0:8080` (في الكود وفي `listen`) لتقبلها
من أجهزة أخرى.

## الطلبات والاستجابات

| حقل `HttpRequest` | مثال |
|---|---|
| `method` | `"GET"` أو `"POST"` |
| `path` | `"/hello"` |
| `query` | `["name": "لينا"]` من `?name=لينا` |
| `headers` | أسماؤها بأحرف صغيرة: `req.headers.get("user-agent")` |
| `body` | النص المرسل مع `POST` أو `PUT` |

المعالج يعيد `HttpResponse`، وهو سجل `{ status, headers, body }`. الدوال المساعدة
`server.text` و`server.html` و`server.json` و`server.redirect` تبنيه لك، أو اكتبه بنفسك:

```elomar
use std.server

fn handle(req: HttpRequest) -> HttpResponse {
    return ({ status: 418, headers: ["X-Reason": "teapot"], body: "أنا إبريق شاي" })
}

fn main() {
    print(handle({ method: "GET", path: "/", query: [:], headers: [:], body: "" }).status)
}
```

ولأن المعالج دالة عادية، يمكنك اختباره دون تشغيل خادم، كما في السطر الأخير.

## واجهة JSON مع قاعدة بيانات

في المستودع مثال كامل في
[`examples/web-api`](https://github.com/abobasel86/elomar-lang/tree/main/examples/web-api):
يحفظ الملاحظات في SQLite ويجيب على `GET /notes` و`POST /notes` و`GET /notes/1`.
والطريقة لحفظ الحالة بين الطلبات هي تمرير قاعدة البيانات إلى المعالج بدالة مجهولة:

```text
server.serve("127.0.0.1:8080", |req| handle(conn, req))
```

## تسجيل الدخول {#login}

تحتاج صفحة الدخول ثلاثة أشياء يرسلها المتصفح أو يحفظها (منذ 1.20):

- `server.form(req)` تقرأ ما أرسله نموذج HTML ‏`<form method="post">` خريطةً: `name=لينا&password=...` تصير
  `["name": "لينا", ...]`.
- `server.cookies(req)` تقرأ ملفات الارتباط (cookies) التي أعادها المتصفح.
- `server.with_cookie(reply, name, value)` تضيف ملف ارتباط إلى الرد. وهو `HttpOnly` (لا تقرؤه سكربتات الصفحة)
  و`SameSite=Lax` (لا ترسله المواقع الأخرى مع نماذجها). والقيمة الفارغة تحذفه، وبها يكون الخروج.

```elomar
use std.server

fn main() {
    let req = { method: "POST", path: "/login", query: [:], headers: ["cookie": "theme=dark"], body: "name=Lina&password=secret+123" }
    let form = server.form(req)
    print(form["name"], form["password"])
    print(server.cookies(req)["theme"])
    let reply = server.with_cookie(server.redirect("/"), "session", "abc")
    print(reply.headers["Set-Cookie"])
}
```

ومع `crypto.hash_password` (انظر [درس صندوق الأدوات](10-toolbox.html#passwords)) وقاعدة بيانات يكتمل موقع
بحسابات. وفي المستودع واحد مكتوب بالعربية كاملًا:
[`examples/login`](https://github.com/abobasel86/elomar-lang/tree/main/examples/login) فيه حساب جديد ودخول وصفحة
خاصة وخروج، واختباراته (`elomar test` في مجلده) تستدعي الموقع بطلبات تُبنى في الاختبار، دون شبكة.

ولتبدأ موقعك أنت منه، يكفي أمر واحد ينشئ المشروع (منذ 1.21):

```bash
elomar new mysite --web
cd mysite
elomar test                 # 7 passed
elomar run src/main.elo     # ثم افتح http://127.0.0.1:8080
```

في المشروع ذلك الموقع في `src/site.elo`، واختباراته في `tests/`، و`elomar.toml` لا يسمح إلا بما يحتاجه: الاستماع على
`127.0.0.1:8080`، وقراءة `public/` (ملف التنسيق)، والكتابة في `data/` حيث تُحفظ الحسابات (`data/site.db`)، فتبقى بعد
إيقاف الموقع. غيّر الصفحات في `src/site.elo` وأبقِ `elomar test` ناجحًا.

## ملفات التنسيق والصور {#static}

`server.static(req, folder)` (بالعربية `خادم.ملف_ثابت`، منذ 1.22) تجيب الطلب بملف من مجلد: `/style.css` يأخذ
`public/style.css`، و`/img/logo.png` يأخذ `public/img/logo.png`، و`/` يأخذ `public/index.html`. وترجع `None` إن لم يوجد
الملف، فيكمل المعالج إلى صفحاته:

```elomar
استخدم قياسي.خادم

دالة عالج(طلب: طلب_ويب) -> رد_ويب !{ملفات} {
    طابق خادم.ملف_ثابت(طلب, "public") {
        قيمة(ملف) => أرجع ملف
        لاشيء => {}
    }
    أرجع خادم.صفحة(200, "<link rel=\"stylesheet\" href=\"/style.css\"><h1>أهلًا</h1>")
}
```

ويجب أن يُذكر المجلد في `filesystem_read` في `elomar.toml` (`filesystem_read = ["public"]`)، وقراءة غيره خطأ. ويُرسل
الملف بنوعه (`text/css` و`image/png` و`text/javascript`…). ولا تجيب إلا طلبات `GET` و`HEAD`، والمسار الذي يحاول الخروج من
المجلد (`/../elomar.toml`) أو يسمي ملفًا مخفيًا (`/.env`) لا يجد شيئًا. ويستعملها مشروع `--web` و`examples/login` لملف
التنسيق.

## HTML الآمن {#escape}

قد يحمل اسمٌ كتبه زائر شيئًا من HTML: `<script>…</script>`. فإن وضعته في الصفحة كما هو عمل في كل متصفح يفتحها.
و`server.escape(text)` (بالعربية `خادم.آمن`، منذ 1.23) تحوّل `&` و`<` و`>` و`"` و`'` إلى ما يقابلها في HTML، فيظهر
النص نصًّا:

```elomar
استخدم قياسي.خادم

دالة رئيسية() {
    ليكن اسم = "<script>alert('hi')</script>"
    اطبع(خادم.آمن(اسم))
    ليكن صفحة = خادم.صفحة(200, "<p>أهلًا {خادم.آمن(اسم)}</p>")
    اطبع(صفحة.المحتوى)
}
```

هرّب كل نص جاء من الخارج (من نموذج، أو من العنوان، أو من قاعدة البيانات) قبل أن يدخل HTML، سواء كان محتوى عنصر أو داخل
خاصية بين علامتي تنصيص (`value="{خادم.آمن(اسم)}"`). ويستعملها `examples/login` وموقع `--web`.

## انشر موقعك {#deploy}

يجيب الموقع على جهازك على `http://127.0.0.1:8080`. ولتضعه على الإنترنت شغّله على خادم (جهاز Linux تستأجره مثلًا) خلف
**وكيل HTTPS**: برنامج مثل Caddy أو nginx يحمل الشهادة، ويجيب الزوار بـHTTPS، ويمرر كل طلب إلى موقعك. ويبقى موقعك
يستمع على `127.0.0.1:8080` الذي لا يصل إليه أحد من خارج الجهاز، فلا يتغير `elomar.toml`.

1. ثبّت Elomar على الخادم وانسخ المشروع إليه:

   ```bash
   curl -fsSL https://raw.githubusercontent.com/abobasel86/elomar-lang/main/install.sh | sh
   cd mysite
   elomar test
   ```

2. أبقِه يعمل، وأعد تشغيله بعد إعادة تشغيل الخادم، بخدمة systemd في `/etc/systemd/system/mysite.service`:

   ```ini
   [Unit]
   Description=mysite
   After=network.target

   [Service]
   WorkingDirectory=/home/me/mysite
   ExecStart=/home/me/.elomar/bin/elomar run src/main.elo
   Restart=always
   User=me

   [Install]
   WantedBy=multi-user.target
   ```

   ثم `sudo systemctl enable --now mysite`. و`WorkingDirectory` مهم: منه تُقرأ المسارات في `elomar.toml` (`public`
   و`data`).

3. ضع الوكيل أمامه. مع Caddy، الذي يجلب الشهادة بنفسه، هذا كل ملف `Caddyfile`:

   ```text
   example.com {
       reverse_proxy 127.0.0.1:8080
   }
   ```

   ومع nginx أضف `proxy_set_header X-Forwarded-Proto $scheme;` بجانب `proxy_pass http://127.0.0.1:8080;`.

يخبر Caddy وذلك السطر في nginx الموقعَ أن الزائر جاء بـHTTPS (بالرأس `X-Forwarded-Proto: https`). وعندها يأخذ كل ملف
ارتباط يضعه الموقع `Secure` أيضًا (منذ 1.23)، فلا يرسل المتصفح الجلسة عبر HTTP المكشوف أبدًا. واحفظ `data/` في نسخك
الاحتياطية: فالحسابات في `data/site.db`.

ولتقبل اتصالات من أجهزة أخرى بلا وكيل (في شبكة بيتك، للتجربة) استمع على `0.0.0.0:8080` في `src/main.elo` وفي `listen`
في `elomar.toml`. ولا تفعل ذلك على الإنترنت: فبلا HTTPS تنتقل كلمات المرور والجلسات مكشوفة.

## الاتصال بخوادم أخرى

```elomar
use std.http
use std.json

type Answer = { ok: Bool }

fn main() {
    match http.get("https://example.com/api/status") {
        Ok(resp) => {
            print(resp.status)
            print(json.parse<Answer>(resp.body))
        }
        Err(e) => print(e.kind(), e.message())
    }
}
```

يجب السماح بالمضيف أولًا: `network_hosts = ["example.com"]` تحت `[permissions]`. وتثق اتصالات HTTPS بالشهادات
المضمّنة في Elomar وبالتي يثق بها نظامك، فتعمل خلف برامج الحماية وخوادم الشركات الوسيطة التي تفحص الاتصالات الآمنة.
