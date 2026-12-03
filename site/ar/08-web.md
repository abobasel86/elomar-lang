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
خاصة وتغيير لكلمة المرور وخروج، واختباراته (`elomar test` في مجلده) تستدعي الموقع بطلبات تُبنى في الاختبار، دون شبكة.

ولتبدأ موقعك أنت منه، يكفي أمر واحد ينشئ المشروع (منذ 1.21):

```bash
elomar new mysite --web
cd mysite
elomar test                 # 12 passed
elomar run src/main.elo     # ثم افتح http://127.0.0.1:8080
```

في المشروع ذلك الموقع في `src/site.elo`، وHTML صفحاته في `templates/`، واختباراته في `tests/`، و`elomar.toml` لا يسمح
إلا بما يحتاجه: الاستماع على `127.0.0.1:8080`، وقراءة `public/` (ملف التنسيق) و`templates/`، والكتابة في `data/` حيث
تُحفظ الحسابات (`data/site.db`)، فتبقى بعد إيقاف الموقع. غيّر الصفحات في `templates/` و`src/site.elo` وأبقِ
`elomar test` ناجحًا.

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
خاصية بين علامتي تنصيص (`value="{خادم.آمن(اسم)}"`). والقوالب، في القسم التالي، تفعل ذلك عنك.

## قوالب الصفحات {#templates}
{% raw %}

الصفحة الكاملة داخل نص صعبة القراءة وسهلة الخطأ. فضع HTML في ملف وحده، `templates/page.html`، واكتب اسمًا بين قوسين
معقوفين مضاعفين حيث توضع كل قيمة:

```html
<!doctype html>
<html lang="ar" dir="rtl">
<head><title>{{title}}</title></head>
<body>
<h1>{{title}}</h1>
{{{content}}}
</body>
</html>
```

و`server.render(file, values)` (بالعربية `خادم.قالب`، منذ 1.24) تقرأ الملف وتملؤه من قاموس، وترجع HTML نصًّا:

```elomar
استخدم قياسي.خادم

دالة صفحة_كاملة(عنوان: نص, محتوى: نص) -> رد_ويب !{ملفات} {
    أرجع خادم.صفحة(200, خادم.قالب("templates/page.html", ["title": عنوان, "content": محتوى]))
}
```

- `{{name}}` تُستبدل بالقيمة **مهرَّبة** كما تفعل `خادم.آمن`، فلا تستطيع قيمةٌ أن تحقن HTML. والمسافات داخلها مسموحة:
  `{{ name }}`. ويصح أن يكون الاسم عربيًا: `{{عنوان}}`.
- `{{{name}}}`، بثلاثة أقواس، تضع القيمة كما هي. فلا تستعملها إلا لـHTML صنعته أنت، كنتيجة قالب آخر.
- الاسم المستعمل في الملف إن غاب عن القاموس خطأ، فيظهر الخطأ الإملائي في اختباراتك فورًا. والقيم التي لا يستعملها الملف
  تُترك.
- يجب أن يكون المجلد في `filesystem_read` (`filesystem_read = ["public", "templates"]`).

ويُقرأ الملف في كل استدعاء، فيظهر تعديل القالب في الطلب التالي بلا إعادة تشغيل الموقع. ويحفظ موقع `--web`
و`examples/login` صفحاتهما في `templates/`.

{% endraw %}
## مسارات فيها متغيرات {#paths}

صفحة لكل منشور أو لكل عضو يكون المتغير في مسارها: `/posts/42` و`/u/لينا`. و`server.match_path(pattern, path)` (بالعربية
`خادم.طابق_مسار`، منذ 1.25) تقارن المسار بنمط يقف فيه `:name` مكان أي جزء، وترجع الأجزاء قاموسًا، أو `None` إن كان للمسار
شكل آخر:

```elomar
استخدم قياسي.خادم

دالة عالج(طلب: طلب_ويب) -> رد_ويب {
    طابق خادم.طابق_مسار("/posts/:id", طلب.المسار) {
        قيمة(أجزاء) => أرجع خادم.نص(200, "المنشور رقم {أجزاء["id"]}")
        لاشيء => {}
    }
    أرجع خادم.نص(404, "غير موجود")
}

دالة رئيسية() {
    ليكن طلب: طلب_ويب = { الطريقة: "GET", المسار: "/posts/42", الاستعلام: [:], الترويسات: [:], المحتوى: "" }
    اطبع(عالج(طلب).المحتوى)
    اطبع(خادم.طابق_مسار("/u/:name/posts/:n", "/u/لينا/posts/7"))
    اطبع(خادم.طابق_مسار("/posts/:id", "/posts/1/edit"))
}
```

يُقسم كلاهما عند `/`، ويجب أن يكون في المسار عدد أجزاء النمط نفسه تمامًا، ولا تهم `/` في آخره. وبقية أجزاء النمط يجب أن
تتساوى. و`طلب.المسار` مفكوك الترميز أصلًا، فـ`/u/%D9%84...` يعطي الاسم العربي نفسه؛ ولتضع اسمًا في رابط رمّزه بـ
`ترميز.ترميز_رابط`. ويستعملها `examples/login` لصفحة عامة لكل عضو، `/u/الاسم`.

## تحديد محاولات الدخول {#attempts}

يجعل Argon2id فحص كل كلمة مرور بطيئًا، لكن يبقى ممكنًا أن يجرّب أحدٌ كلمة بعد كلمة على اسم واحد. فيحفظ `examples/login`
وموقع `--web` كل محاولة فاشلة في جدول، وبعد 5 محاولات فاشلة لاسم واحد خلال 15 دقيقة يجيبان `429` لهذا الاسم، ولو كانت
كلمة المرور صحيحة، حتى تمضي الدقائق:

```elomar
استخدم قياسي.بيانات
استخدم قياسي.وقت

ليكن حد_المحاولات = 5
ليكن مدة_الحد = 15 * 60 * 1000    // 15 دقيقة، بالميلي ثانية كما يرجع وقت.الآن()

دالة محاولات_كثيرة(قاعدة: قاعدة_بيانات, اسم: نص) -> منطقي !{بيانات} {
    ليكن منذ = وقت.الآن() - مدة_الحد
    أرجع طابق بيانات.استعلم_واحدا<صحيح>(قاعدة, "SELECT COUNT(*) FROM failures WHERE name = :name AND at > :since", { name: اسم, since: منذ }) {
        نجاح(قيمة(ع)) => ع >= حد_المحاولات
        _ => خطأ
    }
}

دالة رئيسية() {
    طابق بيانات.افتح(":memory:") {
        نجاح(قاعدة) => {
            بيانات.شغل(قاعدة, "CREATE TABLE failures (name TEXT NOT NULL, at INTEGER NOT NULL)")
            لكل _ في 0..5 {
                بيانات.شغل(قاعدة, "INSERT INTO failures (name, at) VALUES (:name, :at)", { name: "لينا", at: وقت.الآن() })
            }
            اطبع(محاولات_كثيرة(قاعدة, "لينا"), محاولات_كثيرة(قاعدة, "عمر"))
        }
        فشل(خ) => اطبع(خ.الرسالة())
    }
}
```

المحاولة الفاشلة تضيف سطرًا (وتحذف الأسطر الأقدم من المدة)، والدخول الناجح يحذف أسطر ذلك الاسم. والحد لكل اسم، فلا يستطيع
من يخمّن أن يمنع الآخرين، والاسم المجهول يُحسب كالمعروف، فلا تكشف الأجوبة أي الأسماء موجودة. وخلف وكيل تستطيع أن تحدّ
بالعنوان هناك أيضًا: ففي Caddy وnginx حدود للطلبات.

## جلسات تنتهي، وتغيير كلمة المرور {#sessions}

ملف ارتباط الجلسة الذي لا ينتهي يبقى صالحًا أبدًا إن سُرق يومًا. فيحفظ `examples/login` وموقع `--web` وقت بدء كل جلسة،
والجلسة التي مضى عليها أكثر من 30 يومًا لا تُدخل أحدًا، فيدخل العضو من جديد. ويحذف كل دخول جديد الجلسات المنتهية، فلا
يكبر الجدول:

```elomar
استخدم قياسي.بيانات
استخدم قياسي.وقت

ليكن عمر_الجلسة = 30 * 24 * 60 * 60 * 1000    // 30 يومًا، بالميلي ثانية

دالة المستخدم(قاعدة: قاعدة_بيانات, جلسة: نص) -> اختياري<نص> !{بيانات} {
    ليكن منذ = وقت.الآن() - عمر_الجلسة
    أرجع طابق بيانات.استعلم_واحدا<نص>(قاعدة, "SELECT name FROM sessions WHERE id = :id AND at > :since", { id: جلسة, since: منذ }) {
        نجاح(اسم) => اسم
        فشل(_) => لاشيء
    }
}

دالة رئيسية() {
    طابق بيانات.افتح(":memory:") {
        نجاح(قاعدة) => {
            بيانات.شغل(قاعدة, "CREATE TABLE sessions (id TEXT PRIMARY KEY, name TEXT NOT NULL, at INTEGER NOT NULL)")
            بيانات.شغل(قاعدة, "INSERT INTO sessions (id, name, at) VALUES ('new', 'لينا', :now)", { now: وقت.الآن() })
            بيانات.شغل(قاعدة, "INSERT INTO sessions (id, name, at) VALUES ('old', 'عمر', :then)", { then: وقت.الآن() - 31 * 24 * 60 * 60 * 1000 })
            اطبع(المستخدم(قاعدة, "new"), المستخدم(قاعدة, "old"))    // Some(لينا) None
        }
        فشل(خ) => اطبع(خ.الرسالة())
    }
}
```

ويغيّر العضو الذي دخل كلمة مروره في `/password`. تطلب الصفحة كلمة المرور الحالية أيضًا، فلا يغيّرها من وجد الجهاز
مفتوحًا، والكلمة الحالية الخاطئة تُحسب محاولة فاشلة [كالدخول](#attempts). وبعد التغيير يحذف الموقع جلسات العضو الأخرى:
من دخل بالكلمة القديمة في مكان آخر يخرج، وتبقى هذه الجلسة.

القاعدة التي أنشأها إصدار قبل 1.27 ليس في جدول `sessions` فيها عمود `at`، فتضيفه `site.جهز`، وتنتهي الجلسات التي كانت
فيها.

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
