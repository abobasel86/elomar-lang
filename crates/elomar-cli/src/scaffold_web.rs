//! `elomar new <name> --web`: a website with accounts, written in Arabic,
//! that runs and passes its tests at once. Its site and tests are those of
//! `examples/login`, so the two never drift apart.

const SITE: &str = include_str!("../../../examples/login/src/site.elo");
const TEST: &str = include_str!("../../../examples/login/tests/site_test.elo");
const STYLE: &str = include_str!("../../../examples/login/public/style.css");
const PAGE: &str = include_str!("../../../examples/login/templates/page.html");
const FORM: &str = include_str!("../../../examples/login/templates/form.html");
const POST: &str = include_str!("../../../examples/login/templates/post.html");
const POST_FORM: &str = include_str!("../../../examples/login/templates/post-form.html");

const MAIN: &str = r#"// موقع بحسابات: حساب جديد، ودخول، وصفحة خاصة، ومنشورات، وخروج.
//
//   elomar run src/main.elo
//   ثم افتح http://127.0.0.1:8080 في المتصفح.
//
// الصفحات في src/site.elo، وقوالبها (HTML) في templates/، واختباراتها في tests/
// (`elomar test`).
// وما في public (مثل style.css) يُرسل كما هو.
// البيانات في data/site.db، فتبقى الحسابات بعد إيقاف الموقع.
استخدم app.site
استخدم قياسي.خادم
استخدم قياسي.بيانات

دالة main() {
    ليكن قاعدة = طابق بيانات.افتح("data/site.db") {
        نجاح(ق) => ق
        فشل(خ) => {
            اطبع("تعذر فتح قاعدة البيانات: {خ.الرسالة()}")
            أرجع
        }
    }
    طابق site.جهز(قاعدة) {
        نجاح(_) => {}
        فشل(خ) => {
            اطبع(خ.الرسالة())
            أرجع
        }
    }
    اطبع("الموقع يعمل على http://127.0.0.1:8080 (Ctrl+C للإيقاف)")
    طابق خادم.شغل("127.0.0.1:8080", |طلب| site.عالج(قاعدة, طلب)) {
        نجاح(_) => {}
        فشل(خ) => اطبع("خطأ في الخادم: {خ.الرسالة()}")
    }
}
"#;

fn config(name: &str) -> String {
    format!(
        r#"# موقع بحسابات. شغّله بـ `elomar run src/main.elo`، واختبره بـ `elomar test`.
[package]
name = "{name}"
version = "0.1.0"
entry = "src/main.elo"

# كل شيء ممنوع ما لم يُذكر هنا (المواصفة §16.3).
[permissions]
listen = ["127.0.0.1:8080"]      # العنوان الذي يستمع عليه الموقع
filesystem_read = ["public", "templates"]  # ملفات التنسيق والصور، وقوالب الصفحات
filesystem_write = ["data"]      # قاعدة البيانات data/site.db
network_hosts = []
python = false
"#
    )
}

/// The files of a web project.
pub(crate) fn files(name: &str) -> Vec<(&'static str, String)> {
    let test = TEST.replacen(
        "// شغّلها من examples/login بـ `elomar test`",
        "// شغّلها من مجلد المشروع بـ `elomar test`",
        1,
    );
    vec![
        ("elomar.toml", config(name)),
        ("src/main.elo", MAIN.to_string()),
        ("src/site.elo", SITE.to_string()),
        ("tests/site_test.elo", test),
        ("public/style.css", STYLE.to_string()),
        ("templates/page.html", PAGE.to_string()),
        ("templates/form.html", FORM.to_string()),
        ("templates/post.html", POST.to_string()),
        ("templates/post-form.html", POST_FORM.to_string()),
        // The database stays out of version control; the folder stays in.
        ("data/.gitignore", "*\n!.gitignore\n".to_string()),
    ]
}
