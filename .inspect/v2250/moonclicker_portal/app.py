from __future__ import annotations

import hashlib
import os
import platform
import shutil
import re
import secrets
import sqlite3
import time
import zipfile
from datetime import datetime, timezone
from functools import wraps
from pathlib import Path
from typing import Any
from urllib.parse import urlparse
from xml.sax.saxutils import escape as xml_escape

from flask import (
    Flask,
    Response,
    abort,
    flash,
    g,
    jsonify,
    redirect,
    render_template,
    request,
    send_from_directory,
    session,
    url_for,
)
from markupsafe import Markup, escape as html_escape
from werkzeug.middleware.proxy_fix import ProxyFix
from werkzeug.security import check_password_hash, generate_password_hash
from werkzeug.utils import secure_filename

BASE_DIR = Path(__file__).resolve().parent
DATA_DIR = Path(os.environ.get("DATA_DIR", BASE_DIR / "data"))
APK_DIR = DATA_DIR / "apks"
SCRIPT_DIR = DATA_DIR / "scripts"
EXT_DIR = DATA_DIR / "extensions"
DB_PATH = DATA_DIR / "portal.db"
SECRET_KEY_PATH = DATA_DIR / ".secret_key"

MAX_UPLOAD_MB = int(os.environ.get("MAX_UPLOAD_MB", "200"))
APP_STARTED_AT = int(time.time())

for d in (DATA_DIR, APK_DIR, SCRIPT_DIR, EXT_DIR):
    d.mkdir(parents=True, exist_ok=True)


def load_or_create_secret_key() -> str:
    env_key = os.environ.get("SECRET_KEY", "").strip()
    if env_key:
        return env_key
    if SECRET_KEY_PATH.is_file():
        saved = SECRET_KEY_PATH.read_text(encoding="utf-8").strip()
        if saved:
            return saved
    generated = secrets.token_hex(32)
    SECRET_KEY_PATH.write_text(generated, encoding="utf-8")
    try:
        os.chmod(SECRET_KEY_PATH, 0o600)
    except OSError:
        pass
    return generated


app = Flask(__name__)
app.wsgi_app = ProxyFix(app.wsgi_app, x_for=1, x_proto=1, x_host=1, x_prefix=1)  # type: ignore[method-assign]
app.config["SECRET_KEY"] = load_or_create_secret_key()
app.config["MAX_CONTENT_LENGTH"] = MAX_UPLOAD_MB * 1024 * 1024
app.config["SESSION_COOKIE_HTTPONLY"] = True
app.config["SESSION_COOKIE_SAMESITE"] = "Lax"


def get_db() -> sqlite3.Connection:
    if "db" not in g:
        conn = sqlite3.connect(DB_PATH)
        conn.row_factory = sqlite3.Row
        conn.execute("PRAGMA journal_mode=WAL")
        conn.execute("PRAGMA foreign_keys=ON")
        g.db = conn
    return g.db


@app.teardown_appcontext
def close_db(_exc: BaseException | None) -> None:
    db = g.pop("db", None)
    if db is not None:
        db.close()


def init_db() -> None:
    conn = sqlite3.connect(DB_PATH)
    conn.execute("PRAGMA journal_mode=WAL")
    conn.executescript(
        """
        CREATE TABLE IF NOT EXISTS users (
            id INTEGER PRIMARY KEY AUTOINCREMENT,
            username TEXT UNIQUE NOT NULL,
            password_hash TEXT NOT NULL,
            role TEXT NOT NULL DEFAULT 'user',
            created_at INTEGER NOT NULL
        );

        CREATE TABLE IF NOT EXISTS apks (
            id INTEGER PRIMARY KEY AUTOINCREMENT,
            version TEXT NOT NULL,
            abi TEXT NOT NULL DEFAULT 'arm64-v8a',
            build_type TEXT NOT NULL DEFAULT 'release',
            filename TEXT NOT NULL,
            changelog TEXT NOT NULL DEFAULT '',
            sha256 TEXT NOT NULL,
            size_bytes INTEGER NOT NULL,
            downloads INTEGER NOT NULL DEFAULT 0,
            is_latest INTEGER NOT NULL DEFAULT 1,
            created_at INTEGER NOT NULL
        );

        CREATE TABLE IF NOT EXISTS scripts (
            id INTEGER PRIMARY KEY AUTOINCREMENT,
            name TEXT NOT NULL,
            version TEXT NOT NULL DEFAULT '1.0.0',
            category TEXT NOT NULL DEFAULT '通用',
            description TEXT NOT NULL DEFAULT '',
            filename TEXT NOT NULL,
            sha256 TEXT NOT NULL,
            size_bytes INTEGER NOT NULL,
            downloads INTEGER NOT NULL DEFAULT 0,
            author_id INTEGER,
            author_name TEXT NOT NULL DEFAULT '匿名',
            created_at INTEGER NOT NULL,
            updated_at INTEGER NOT NULL,
            FOREIGN KEY (author_id) REFERENCES users(id) ON DELETE SET NULL
        );

        CREATE TABLE IF NOT EXISTS extensions (
            id INTEGER PRIMARY KEY AUTOINCREMENT,
            slug TEXT UNIQUE NOT NULL,
            name TEXT NOT NULL,
            version TEXT NOT NULL DEFAULT '1.0.0',
            description TEXT NOT NULL DEFAULT '',
            filename TEXT NOT NULL,
            sha256 TEXT NOT NULL,
            size_bytes INTEGER NOT NULL,
            downloads INTEGER NOT NULL DEFAULT 0,
            updated_at INTEGER NOT NULL
        );

        CREATE TABLE IF NOT EXISTS guestbook (
            id INTEGER PRIMARY KEY AUTOINCREMENT,
            nickname TEXT NOT NULL DEFAULT '匿名用户',
            contact TEXT NOT NULL DEFAULT '',
            message TEXT NOT NULL,
            ip_hash TEXT NOT NULL DEFAULT '',
            user_id INTEGER,
            created_at INTEGER NOT NULL
        );

        CREATE TABLE IF NOT EXISTS api_tokens (
            id INTEGER PRIMARY KEY AUTOINCREMENT,
            label TEXT NOT NULL,
            token_hash TEXT UNIQUE NOT NULL,
            token_prefix TEXT NOT NULL,
            created_at INTEGER NOT NULL
        );
        """
    )

    # 兼容旧库：若 guestbook 缺少扩展列则平滑迁移
    cols = {row[1] for row in conn.execute("PRAGMA table_info(guestbook)").fetchall()}
    if "user_id" not in cols:
        conn.execute("ALTER TABLE guestbook ADD COLUMN user_id INTEGER")
    if "category" not in cols:
        conn.execute("ALTER TABLE guestbook ADD COLUMN category TEXT NOT NULL DEFAULT '讨论'")
    if "admin_reply" not in cols:
        conn.execute("ALTER TABLE guestbook ADD COLUMN admin_reply TEXT NOT NULL DEFAULT ''")
    if "replied_at" not in cols:
        conn.execute("ALTER TABLE guestbook ADD COLUMN replied_at INTEGER NOT NULL DEFAULT 0")
    if "replied_by" not in cols:
        conn.execute("ALTER TABLE guestbook ADD COLUMN replied_by TEXT NOT NULL DEFAULT ''")

    admin_user = os.environ.get("ADMIN_USERNAME", "").strip()
    admin_pass = os.environ.get("ADMIN_PASSWORD", "").strip()
    if admin_user and admin_pass:
        existing = conn.execute("SELECT id FROM users WHERE username = ?", (admin_user,)).fetchone()
        if not existing:
            conn.execute(
                "INSERT INTO users (username, password_hash, role, created_at) VALUES (?, ?, 'admin', ?)",
                (admin_user, generate_password_hash(admin_pass), int(time.time())),
            )

    env_token = os.environ.get("UPLOAD_API_TOKEN", "").strip()
    if env_token:
        t_hash = hashlib.sha256(env_token.encode("utf-8")).hexdigest()
        existing_t = conn.execute("SELECT id FROM api_tokens WHERE token_hash = ?", (t_hash,)).fetchone()
        if not existing_t:
            conn.execute(
                "INSERT INTO api_tokens (label, token_hash, token_prefix, created_at) VALUES (?, ?, ?, ?)",
                ("ENV_DEFAULT", t_hash, env_token[:8] + "…", int(time.time())),
            )
    conn.commit()
    conn.close()


init_db()


def sha256_of_file(path: Path) -> str:
    h = hashlib.sha256()
    with path.open("rb") as f:
        for chunk in iter(lambda: f.read(1024 * 1024), b""):
            h.update(chunk)
    return h.hexdigest()


def safe_store_name(original_name: str, allowed_exts: set[str] | None = None) -> tuple[str, str]:
    cleaned = secure_filename(original_name or "file")
    if not cleaned:
        cleaned = "file"
    ext = Path(cleaned).suffix.lower()
    if allowed_exts and ext not in allowed_exts:
        allowed_str = "、".join(sorted(allowed_exts))
        raise ValueError(f"不支持的文件类型（{ext or '无后缀'}），请上传 {allowed_str} 格式的文件。")
    stem = Path(cleaned).stem[:40] or "file"
    unique_name = f"{stem}_{int(time.time())}_{secrets.token_hex(4)}{ext}"
    return unique_name, ext


def validate_zip_archive(path: Path) -> bool:
    if not zipfile.is_zipfile(path):
        return False
    try:
        with zipfile.ZipFile(path, "r") as zf:
            if not zf.namelist():
                return False
            for name in zf.namelist():
                if name.startswith("/") or ".." in Path(name).parts:
                    return False
    except zipfile.BadZipFile:
        return False
    return True


def sanitize_slug(raw: str) -> str:
    slug = re.sub(r"[^a-zA-Z0-9_-]", "-", raw.strip().lower()).strip("-")
    return slug[:64] or f"ext-{secrets.token_hex(3)}"


def safe_redirect_target(fallback_endpoint: str, **values: Any) -> str:
    ref = request.referrer or ""
    if ref:
        parsed = urlparse(ref)
        if not parsed.netloc or parsed.netloc == request.host:
            path = parsed.path or "/"
            if parsed.query:
                path += f"?{parsed.query}"
            if path.startswith("/") and not path.startswith("//"):
                return path
    return url_for(fallback_endpoint, **values)


def format_size(size_bytes: int) -> str:
    if size_bytes < 1024:
        return f"{size_bytes}\u00a0B"
    if size_bytes < 1024 * 1024:
        return f"{size_bytes / 1024:.1f}\u00a0KB"
    if size_bytes < 1024 * 1024 * 1024:
        return f"{size_bytes / (1024 * 1024):.2f}\u00a0MB"
    return f"{size_bytes / (1024 * 1024 * 1024):.2f}\u00a0GB"


def format_time(ts: int) -> str:
    return time.strftime("%Y-%m-%d %H:%M", time.localtime(ts))


app.jinja_env.filters["fmt_size"] = format_size
app.jinja_env.filters["fmt_time"] = format_time

_GB_FENCE_RE = re.compile(r"```([A-Za-z0-9_+-]{0,20})[ \t]*\n([\s\S]*?)```")
_GB_INLINE_CODE_RE = re.compile(r"`([^`\n]{1,160})`")


def _format_gb_plain_segment(segment: str) -> str:
    escaped = str(html_escape(segment))
    return _GB_INLINE_CODE_RE.sub(r'<code class="gb-inline-code">\1</code>', escaped)


def format_guestbook_text(text: Any) -> Markup:
    """安全渲染留言与官方回复：仅允许反引号行内代码与围栏代码块，所有用户输入严格 HTML 转义。"""
    raw = str(text or "").replace("\r\n", "\n").replace("\r", "\n")
    if not raw:
        return Markup("")

    parts: list[str] = []
    last = 0
    for match in _GB_FENCE_RE.finditer(raw):
        before = raw[last:match.start()]
        if last > 0 and before.startswith("\n"):
            before = before[1:]
        if before.endswith("\n"):
            before = before[:-1]
        if before:
            parts.append(f'<span class="gb-text-seg">{_format_gb_plain_segment(before)}</span>')

        lang = (match.group(1) or "").strip().lower() or "code"
        code_raw = match.group(2)
        if code_raw.endswith("\n"):
            code_raw = code_raw[:-1]
        code_esc = str(html_escape(code_raw))
        parts.append(
            '<div class="gb-code-block">'
            '<div class="gb-code-head">'
            f'<span class="gb-code-lang" translate="no">{lang}</span>'
            f'<button type="button" class="gb-code-copy" data-copy="{code_esc}">复制代码</button>'
            '</div>'
            f'<pre class="gb-code-pre"><code translate="no">{code_esc}</code></pre>'
            '</div>'
        )
        last = match.end()

    tail = raw[last:]
    if last > 0 and tail.startswith("\n"):
        tail = tail[1:]
    if tail:
        parts.append(f'<span class="gb-text-seg">{_format_gb_plain_segment(tail)}</span>')

    return Markup("".join(parts))


app.jinja_env.filters["fmt_gb_text"] = format_guestbook_text


# ----------------- CSRF 与鉴权 -----------------

def get_csrf_token() -> str:
    token = session.get("_csrf_token")
    if not token:
        token = secrets.token_urlsafe(32)
        session["_csrf_token"] = token
    return token


@app.before_request
def verify_csrf_on_form_post() -> None:
    if request.method in ("POST", "PUT", "PATCH", "DELETE"):
        if request.path.startswith("/api/"):
            return
        sent = request.form.get("csrf_token") or request.headers.get("X-CSRF-Token") or ""
        expected = session.get("_csrf_token", "")
        if not expected or not secrets.compare_digest(sent, expected):
            flash("表单安全校验已过期，请刷新页面后重试。", "warn")
            abort(400)


def current_user() -> sqlite3.Row | None:
    uid = session.get("user_id")
    if not uid:
        return None
    user = get_db().execute("SELECT id, username, role, created_at FROM users WHERE id = ?", (uid,)).fetchone()
    if user is None:
        session.pop("user_id", None)
    return user


def has_valid_api_token() -> bool:
    auth = request.headers.get("Authorization", "")
    token = ""
    if auth.lower().startswith("bearer "):
        token = auth[7:].strip()
    if not token:
        token = request.headers.get("X-API-Token", "").strip()
    if not token:
        return False
    t_hash = hashlib.sha256(token.encode("utf-8")).hexdigest()
    row = get_db().execute("SELECT id FROM api_tokens WHERE token_hash = ?", (t_hash,)).fetchone()
    return row is not None


def login_required(fn):
    @wraps(fn)
    def wrapper(*args: Any, **kwargs: Any):
        if current_user() is None:
            flash("请先登录账号后再继续操作。", "warn")
            return redirect(url_for("login", next=request.path))
        return fn(*args, **kwargs)

    return wrapper


def admin_required(fn):
    @wraps(fn)
    def wrapper(*args: Any, **kwargs: Any):
        user = current_user()
        if user is None:
            flash("请先使用管理员账号登录。", "warn")
            return redirect(url_for("login", next=request.path))
        if user["role"] != "admin":
            abort(403)
        return fn(*args, **kwargs)

    return wrapper


@app.context_processor
def inject_globals() -> dict[str, Any]:
    return {
        "me": current_user(),
        "csrf_token": get_csrf_token(),
        "max_upload_mb": MAX_UPLOAD_MB,
    }


# ----------------- 错误页面 -----------------

@app.errorhandler(400)
def err_400(_e):
    return render_template("error.html", code=400, title="请求无效", detail="提交的参数或安全令牌校验未通过，请返回上一页刷新后重试。"), 400


@app.errorhandler(403)
def err_403(_e):
    return render_template("error.html", code=403, title="无权访问", detail="当前账号没有执行该操作的权限，请切换管理员账号或返回首页。"), 403


@app.errorhandler(404)
def err_404(_e):
    return render_template("error.html", code=404, title="页面不存在", detail="你访问的资源可能已被删除或链接有误，请返回首页继续浏览。"), 404


@app.errorhandler(413)
def err_413(_e):
    return render_template("error.html", code=413, title="文件超出大小限制", detail=f"单个上传文件不能超过 {MAX_UPLOAD_MB}\u00a0MB，请压缩后重新上传。"), 413


@app.errorhandler(500)
def err_500(_e):
    return render_template("error.html", code=500, title="服务器内部错误", detail="处理请求时发生意外错误，请稍后重试或查看服务日志。"), 500


# ----------------- 前台首页与 APK 下载 -----------------

@app.route("/")
def index():
    db = get_db()
    latest_apk = db.execute("SELECT * FROM apks WHERE is_latest = 1 ORDER BY id DESC LIMIT 1").fetchone()
    recent_scripts = db.execute("SELECT * FROM scripts ORDER BY updated_at DESC LIMIT 6").fetchall()
    guestbook_count = db.execute("SELECT COUNT(*) FROM guestbook").fetchone()[0]
    stats = {
        "apks": db.execute("SELECT COUNT(*) FROM apks").fetchone()[0],
        "scripts": db.execute("SELECT COUNT(*) FROM scripts").fetchone()[0],
        "extensions": db.execute("SELECT COUNT(*) FROM extensions").fetchone()[0],
        "guestbook": guestbook_count,
        "messages": guestbook_count,
    }
    return render_template("index.html", latest_apk=latest_apk, recent_scripts=recent_scripts, stats=stats)


APK_ABIS = ["arm64-v8a", "universal", "x86_64", "x86", "armeabi-v7a"]


def _query_apks(db: sqlite3.Connection, q: str, abi: str, build_type: str, sort: str) -> list[sqlite3.Row]:
    sql = "SELECT * FROM apks WHERE 1=1"
    params: list[Any] = []
    if q:
        sql += " AND (version LIKE ? OR changelog LIKE ? OR abi LIKE ?)"
        params.extend([f"%{q}%", f"%{q}%", f"%{q}%"])
    if abi:
        sql += " AND abi = ?"
        params.append(abi)
    if build_type in ("release", "debug"):
        sql += " AND build_type = ?"
        params.append(build_type)
    if sort == "downloads":
        sql += " ORDER BY downloads DESC, id DESC"
    else:
        sql += " ORDER BY is_latest DESC, id DESC"
    return db.execute(sql, params).fetchall()


@app.route("/releases")
def releases():
    db = get_db()
    q = request.args.get("q", "").strip()
    abi = request.args.get("abi", "").strip()
    build_type = request.args.get("build_type", "").strip().lower()
    if build_type not in ("release", "debug"):
        build_type = ""
    sort = request.args.get("sort", "newest").strip().lower()
    if sort not in ("newest", "downloads"):
        sort = "newest"

    rows = _query_apks(db, q, abi, build_type, sort)
    latest_apk = db.execute("SELECT * FROM apks WHERE is_latest = 1 ORDER BY id DESC LIMIT 1").fetchone()
    agg = db.execute("SELECT COUNT(*) AS cnt, COALESCE(SUM(downloads), 0) AS dl FROM apks").fetchone()

    existing_abis = [r["abi"] for r in db.execute("SELECT DISTINCT abi FROM apks ORDER BY abi ASC").fetchall()]
    abi_options = list(dict.fromkeys(APK_ABIS + existing_abis))

    return render_template(
        "releases.html",
        releases=rows,
        latest_apk=latest_apk,
        abi_options=abi_options,
        total_count=agg["cnt"],
        total_downloads=agg["dl"],
        q=q,
        active_abi=abi,
        active_build_type=build_type,
        active_sort=sort,
    )


@app.route("/download/latest")
def download_latest_apk():
    db = get_db()
    apk = db.execute("SELECT * FROM apks WHERE is_latest = 1 ORDER BY id DESC LIMIT 1").fetchone()
    if not apk:
        flash("暂无可下载的 APK，请管理员前往后台上传。", "warn")
        return redirect(url_for("index"))
    if not (APK_DIR / apk["filename"]).is_file():
        flash("安装包文件在磁盘中缺失，请联系管理员重新上传。", "error")
        return redirect(url_for("index"))
    db.execute("UPDATE apks SET downloads = downloads + 1 WHERE id = ?", (apk["id"],))
    db.commit()
    ext = Path(apk["filename"]).suffix.lower() or ".apk"
    return send_from_directory(APK_DIR, apk["filename"], as_attachment=True, download_name=f"AutoLua_{apk['version']}_{apk['abi']}{ext}")


@app.route("/download/apk/<int:apk_id>")
def download_apk(apk_id: int):
    db = get_db()
    apk = db.execute("SELECT * FROM apks WHERE id = ?", (apk_id,)).fetchone()
    if not apk or not (APK_DIR / apk["filename"]).is_file():
        abort(404)
    db.execute("UPDATE apks SET downloads = downloads + 1 WHERE id = ?", (apk_id,))
    db.commit()
    ext = Path(apk["filename"]).suffix.lower() or ".apk"
    return send_from_directory(APK_DIR, apk["filename"], as_attachment=True, download_name=f"AutoLua_{apk['version']}_{apk['abi']}{ext}")


# ----------------- 账户闭环：注册 / 登录 / 退出 / 改密 / 注销 -----------------

@app.route("/api/v1/auth/check-username")
def api_check_username():
    username = request.args.get("u", "").strip()
    if not username:
        return jsonify({"valid": False, "available": False, "message": "请输入用户名"})
    if not re.fullmatch(r"[a-zA-Z0-9_\u4e00-\u9fa5]{3,24}", username):
        return jsonify({
            "valid": False,
            "available": False,
            "message": "需为 3~24 位字母、数字、下划线或中文",
        })
    db = get_db()
    exists = db.execute("SELECT 1 FROM users WHERE username = ?", (username,)).fetchone() is not None
    if exists:
        return jsonify({
            "valid": True,
            "available": False,
            "message": "该用户名已被注册，请换一个或直接登录",
        })
    return jsonify({
        "valid": True,
        "available": True,
        "message": "用户名可用",
    })


@app.route("/register", methods=["GET", "POST"])
def register():
    if current_user() is not None:
        return redirect(url_for("account"))
    db = get_db()
    is_first_user = db.execute("SELECT COUNT(*) FROM users").fetchone()[0] == 0
    if request.method == "POST":
        username = request.form.get("username", "").strip()
        password = request.form.get("password", "")
        confirm = request.form.get("confirm_password", "")
        if not re.fullmatch(r"[a-zA-Z0-9_\u4e00-\u9fa5]{3,24}", username):
            flash("用户名需为 3~24 位字母、数字、下划线或中文，请修改后重试。", "error")
            return render_template("auth.html", mode="register", username=username, is_first_user=is_first_user)
        if len(password) < 6:
            flash("密码长度至少 6 位，请重新设置。", "error")
            return render_template("auth.html", mode="register", username=username, is_first_user=is_first_user)
        if password != confirm:
            flash("两次输入的密码不一致，请核对后重试。", "error")
            return render_template("auth.html", mode="register", username=username, is_first_user=is_first_user)

        if db.execute("SELECT id FROM users WHERE username = ?", (username,)).fetchone():
            flash("该用户名已被注册，请换一个用户名或直接登录。", "error")
            return render_template("auth.html", mode="register", username=username, is_first_user=is_first_user)

        user_count = db.execute("SELECT COUNT(*) FROM users").fetchone()[0]
        role = "admin" if user_count == 0 else "user"
        cur = db.execute(
            "INSERT INTO users (username, password_hash, role, created_at) VALUES (?, ?, ?, ?)",
            (username, generate_password_hash(password), role, int(time.time())),
        )
        db.commit()
        session["user_id"] = cur.lastrowid
        flash("注册成功，已自动登录。" + ("首个账号已自动授予管理员权限。" if role == "admin" else ""), "ok")
        if role == "admin":
            return redirect(url_for("admin"))
        next_url = request.args.get("next", "")
        if next_url.startswith("/") and not next_url.startswith("//"):
            return redirect(next_url)
        return redirect(url_for("scripts"))

    return render_template("auth.html", mode="register", username="", is_first_user=is_first_user)


@app.route("/login", methods=["GET", "POST"])
def login():
    if current_user() is not None:
        return redirect(url_for("account"))
    db = get_db()
    is_first_user = db.execute("SELECT COUNT(*) FROM users").fetchone()[0] == 0
    if request.method == "POST":
        username = request.form.get("username", "").strip()
        password = request.form.get("password", "")
        user = db.execute("SELECT * FROM users WHERE username = ?", (username,)).fetchone()
        if not user or not check_password_hash(user["password_hash"], password):
            flash("用户名或密码错误，请检查拼写后重试。", "error")
            return render_template("auth.html", mode="login", username=username, is_first_user=is_first_user)
        session["user_id"] = user["id"]
        flash(f"已登录账号 {user['username']}。", "ok")
        next_url = request.args.get("next", "")
        if next_url.startswith("/") and not next_url.startswith("//"):
            return redirect(next_url)
        return redirect(url_for("index"))

    return render_template("auth.html", mode="login", username="", is_first_user=is_first_user)


@app.route("/logout", methods=["POST"])
@login_required
def logout():
    session.clear()
    flash("已安全退出登录。", "ok")
    return redirect(url_for("index"))


@app.route("/account")
@login_required
def account():
    db = get_db()
    user = current_user()
    assert user is not None
    my_scripts = db.execute("SELECT * FROM scripts WHERE author_id = ? ORDER BY updated_at DESC", (user["id"],)).fetchall()
    my_messages = db.execute("SELECT * FROM guestbook WHERE user_id = ? ORDER BY id DESC LIMIT 20", (user["id"],)).fetchall()
    my_scripts_downloads = sum((s["downloads"] or 0) for s in my_scripts)
    msg_agg = db.execute(
        "SELECT COUNT(*) AS cnt, COALESCE(SUM(CASE WHEN admin_reply != '' THEN 1 ELSE 0 END), 0) AS rep FROM guestbook WHERE user_id = ?",
        (user["id"],),
    ).fetchone()
    my_messages_total = msg_agg["cnt"] or 0
    my_replied_count = msg_agg["rep"] or 0
    admin_count = db.execute("SELECT COUNT(*) FROM users WHERE role = 'admin'").fetchone()[0]
    can_delete_self = not (user["role"] == "admin" and admin_count <= 1)
    return render_template(
        "account.html",
        my_scripts=my_scripts,
        my_messages=my_messages,
        my_scripts_downloads=my_scripts_downloads,
        my_messages_total=my_messages_total,
        my_replied_count=my_replied_count,
        can_delete_self=can_delete_self,
    )


@app.route("/api/v1/account/activity")
@login_required
def api_account_activity():
    db = get_db()
    user = current_user()
    assert user is not None
    my_scripts = db.execute(
        "SELECT id, name, version, size_bytes, downloads, updated_at FROM scripts WHERE author_id = ? ORDER BY updated_at DESC",
        (user["id"],),
    ).fetchall()
    my_messages = db.execute(
        "SELECT id, category, message, created_at, admin_reply, replied_at, replied_by FROM guestbook WHERE user_id = ? ORDER BY id DESC LIMIT 20",
        (user["id"],),
    ).fetchall()
    msg_agg = db.execute(
        "SELECT COUNT(*) AS cnt, COALESCE(SUM(CASE WHEN admin_reply != '' THEN 1 ELSE 0 END), 0) AS rep FROM guestbook WHERE user_id = ?",
        (user["id"],),
    ).fetchone()
    total_downloads = sum((s["downloads"] or 0) for s in my_scripts)
    return jsonify({
        "stats": {
            "scriptCount": len(my_scripts),
            "totalDownloads": total_downloads,
            "messageCount": msg_agg["cnt"] or 0,
            "repliedCount": msg_agg["rep"] or 0,
        },
        "scripts": [
            {
                "id": s["id"],
                "name": s["name"],
                "version": s["version"],
                "sizeBytes": s["size_bytes"] or 0,
                "sizeFormatted": format_size(s["size_bytes"] or 0),
                "downloads": s["downloads"] or 0,
                "updatedAt": s["updated_at"] or 0,
                "inspectUrl": url_for("scripts", inspect=s["id"]),
                "downloadUrl": url_for("download_script", script_id=s["id"]),
                "deleteUrl": url_for("delete_script", script_id=s["id"]),
            }
            for s in my_scripts
        ],
        "messages": [
            {
                "id": m["id"],
                "category": m["category"] or "讨论",
                "message": m["message"],
                "createdAt": m["created_at"] or 0,
                "adminReply": m["admin_reply"] or "",
                "repliedAt": m["replied_at"] or 0,
                "repliedBy": m["replied_by"] or "",
                "deleteUrl": url_for("delete_message", msg_id=m["id"]),
            }
            for m in my_messages
        ],
    })


@app.route("/account/password", methods=["POST"])
@login_required
def account_change_password():
    db = get_db()
    user = current_user()
    assert user is not None
    old_pw = request.form.get("old_password", "")
    new_pw = request.form.get("new_password", "")
    confirm_pw = request.form.get("confirm_password", "")

    row = db.execute("SELECT password_hash FROM users WHERE id = ?", (user["id"],)).fetchone()
    if not row or not check_password_hash(row["password_hash"], old_pw):
        flash("当前密码不正确，请重新输入。", "error")
        return redirect(url_for("account"))
    if len(new_pw) < 6:
        flash("新密码长度至少 6 位。", "error")
        return redirect(url_for("account"))
    if new_pw != confirm_pw:
        flash("两次输入的新密码不一致。", "error")
        return redirect(url_for("account"))

    db.execute("UPDATE users SET password_hash = ? WHERE id = ?", (generate_password_hash(new_pw), user["id"]))
    db.commit()
    flash("密码已更新。", "ok")
    return redirect(url_for("account"))


@app.route("/account/delete", methods=["POST"])
@login_required
def account_delete():
    db = get_db()
    user = current_user()
    assert user is not None
    password = request.form.get("password", "")
    delete_scripts = request.form.get("delete_scripts") == "1"

    row = db.execute("SELECT password_hash, role FROM users WHERE id = ?", (user["id"],)).fetchone()
    if not row or not check_password_hash(row["password_hash"], password):
        flash("登录密码校验失败，无法注销账号。", "error")
        return redirect(url_for("account"))

    if row["role"] == "admin":
        admin_count = db.execute("SELECT COUNT(*) FROM users WHERE role = 'admin'").fetchone()[0]
        if admin_count <= 1:
            flash("系统至少需要保留 1 位管理员，请先在后台指定其他管理员后再注销。", "warn")
            return redirect(url_for("account"))

    if delete_scripts:
        owned = db.execute("SELECT id, filename FROM scripts WHERE author_id = ?", (user["id"],)).fetchall()
        for s in owned:
            p = SCRIPT_DIR / s["filename"]
            if p.is_file():
                p.unlink()
        db.execute("DELETE FROM scripts WHERE author_id = ?", (user["id"],))

    db.execute("DELETE FROM users WHERE id = ?", (user["id"],))
    db.commit()
    session.clear()
    flash("账号已永久注销。", "ok")
    return redirect(url_for("index"))


# ----------------- 脚本 ZIP 广场（发布 / 检索 / 更新 / 删除） -----------------

SCRIPT_CATEGORIES = ["通用", "游戏", "日常", "图色", "工具"]
TEXT_PREVIEW_EXTS = {
    ".lua", ".md", ".txt", ".json", ".yaml", ".yml", ".ini", ".toml",
    ".cfg", ".conf", ".xml", ".csv", ".sh", ".bat", ".py", ".js", ".ts",
    ".html", ".css", ".properties",
}
TEXT_PREVIEW_NAMES = {"readme", "license", "changelog", "manifest"}
IMAGE_EXTS = {".png", ".jpg", ".jpeg", ".webp", ".bmp", ".gif", ".svg"}
MAX_INSPECT_ENTRIES = 200
MAX_PREVIEW_BYTES = 24 * 1024


def _query_scripts(db: sqlite3.Connection, q: str, cat: str, sort: str, author: str = "") -> list[sqlite3.Row]:
    sql = "SELECT * FROM scripts WHERE 1=1"
    params: list[Any] = []
    if q:
        sql += " AND (name LIKE ? OR description LIKE ? OR author_name LIKE ?)"
        params.extend([f"%{q}%", f"%{q}%", f"%{q}%"])
    if cat:
        sql += " AND category = ?"
        params.append(cat)
    if author:
        sql += " AND author_name = ?"
        params.append(author)
    if sort == "downloads":
        sql += " ORDER BY downloads DESC, updated_at DESC, id DESC"
    else:
        sql += " ORDER BY updated_at DESC, id DESC"
    return db.execute(sql, params).fetchall()


def _script_category_counts(db: sqlite3.Connection) -> dict[str, int]:
    rows = db.execute("SELECT category, COUNT(*) AS cnt FROM scripts GROUP BY category").fetchall()
    return {r["category"]: r["cnt"] for r in rows}


def _is_safe_zip_member(name: str) -> bool:
    if not name or name.startswith("/") or "\\" in name:
        return False
    parts = Path(name).parts
    if not parts or ".." in parts:
        return False
    if parts[0] == "__MACOSX" or parts[-1] == ".DS_Store":
        return False
    return True


def _classify_zip_entry(name: str) -> tuple[str, bool]:
    p = Path(name)
    ext = p.suffix.lower()
    stem = p.stem.lower()
    if ext == ".lua":
        return "lua", True
    if ext in (".md", ".txt") or (not ext and stem in TEXT_PREVIEW_NAMES):
        return "doc", True
    if ext in (".json", ".yaml", ".yml", ".ini", ".toml", ".cfg", ".conf", ".xml", ".properties"):
        return "config", True
    if ext in IMAGE_EXTS:
        return "image", False
    if ext in TEXT_PREVIEW_EXTS:
        return "code", True
    return "file", False


def _read_zip_text_preview(zf: zipfile.ZipFile, member_name: str, max_bytes: int = MAX_PREVIEW_BYTES) -> dict[str, Any]:
    info = zf.getinfo(member_name)
    if info.is_dir():
        return {"path": member_name, "isBinary": True, "reason": "directory", "sizeBytes": 0, "content": "", "truncated": False}
    with zf.open(info, "r") as fp:
        raw = fp.read(max_bytes + 1)
    truncated = len(raw) > max_bytes
    if truncated:
        raw = raw[:max_bytes]
    if b"\x00" in raw[:4096]:
        return {
            "path": member_name,
            "isBinary": True,
            "reason": "binary_content",
            "sizeBytes": info.file_size,
            "content": "",
            "truncated": False,
        }
    try:
        text = raw.decode("utf-8")
    except UnicodeDecodeError:
        text = raw.decode("utf-8", errors="replace")
    return {
        "path": member_name,
        "isBinary": False,
        "sizeBytes": info.file_size,
        "content": text,
        "truncated": truncated,
    }


def _pick_default_preview_path(files: list[dict[str, Any]]) -> str | None:
    previewables = [f for f in files if f["previewable"]]
    if not previewables:
        return None

    def _priority(item: dict[str, Any]) -> tuple[int, int, str]:
        p = Path(item["path"])
        name_l = p.name.lower()
        depth = len(p.parts)
        if name_l in ("readme.md", "readme.txt", "readme"):
            return (0, depth, item["path"].lower())
        if name_l in ("main.lua", "init.lua", "index.lua"):
            return (1, depth, item["path"].lower())
        if p.suffix.lower() == ".lua":
            return (2, depth, item["path"].lower())
        if item["kind"] == "doc":
            return (3, depth, item["path"].lower())
        return (4, depth, item["path"].lower())

    return min(previewables, key=_priority)["path"]


def _inspect_script_zip(zip_path: Path) -> dict[str, Any]:
    with zipfile.ZipFile(zip_path, "r") as zf:
        all_files: list[dict[str, Any]] = []
        lua_count = 0
        has_readme = False
        total_uncompressed = 0

        for info in zf.infolist():
            if info.is_dir():
                continue
            name = info.filename
            if not _is_safe_zip_member(name):
                continue
            kind, previewable = _classify_zip_entry(name)
            if kind == "lua":
                lua_count += 1
            if Path(name).name.lower() in ("readme.md", "readme.txt", "readme"):
                has_readme = True
            total_uncompressed += max(0, info.file_size)
            all_files.append({
                "path": name,
                "sizeBytes": info.file_size,
                "kind": kind,
                "previewable": previewable,
            })

        all_files.sort(key=lambda item: (item["path"].lower(), item["path"]))
        total_files = len(all_files)
        truncated_list = total_files > MAX_INSPECT_ENTRIES
        visible_files = all_files[:MAX_INSPECT_ENTRIES]

        default_path = _pick_default_preview_path(visible_files)
        default_preview = _read_zip_text_preview(zf, default_path) if default_path else None

    return {
        "totalFiles": total_files,
        "luaCount": lua_count,
        "hasReadme": has_readme,
        "totalUncompressedBytes": total_uncompressed,
        "truncatedList": truncated_list,
        "files": visible_files,
        "defaultPreview": default_preview,
    }


@app.route("/scripts", methods=["GET", "POST"])
def scripts():
    db = get_db()
    if request.method == "POST":
        user = current_user()
        if not user:
            flash("请先登录后再发布脚本。", "warn")
            return redirect(url_for("login", next=url_for("scripts")))

        name = request.form.get("name", "").strip()
        version = request.form.get("version", "1.0.0").strip() or "1.0.0"
        category = request.form.get("category", "通用").strip() or "通用"
        description = request.form.get("description", "").strip()
        upload = request.files.get("file")

        if not name:
            flash("请填写脚本名称。", "error")
            return redirect(url_for("scripts"))
        if not upload or not upload.filename:
            flash("请选择要上传的 .zip 脚本包。", "error")
            return redirect(url_for("scripts"))

        try:
            stored_name, _ = safe_store_name(upload.filename, {".zip"})
        except ValueError as e:
            flash(str(e), "error")
            return redirect(url_for("scripts"))

        dst = SCRIPT_DIR / stored_name
        upload.save(dst)
        if not validate_zip_archive(dst):
            dst.unlink(missing_ok=True)
            flash("上传的文件不是有效的 ZIP 压缩包（或包含不安全路径），请重新打包后上传。", "error")
            return redirect(url_for("scripts"))

        digest = sha256_of_file(dst)
        size = dst.stat().st_size
        now = int(time.time())
        db.execute(
            """
            INSERT INTO scripts (name, version, category, description, filename, sha256, size_bytes, author_id, author_name, created_at, updated_at)
            VALUES (?, ?, ?, ?, ?, ?, ?, ?, ?, ?, ?)
            """,
            (name[:60], version[:24], category[:20], description[:1000], stored_name, digest, size, user["id"], user["username"], now, now),
        )
        db.commit()
        flash(f"脚本「{name}」已发布。", "ok")
        return redirect(url_for("scripts"))

    q = request.args.get("q", "").strip()
    cat = request.args.get("category", "").strip()
    author = request.args.get("author", "").strip()
    sort = request.args.get("sort", "newest").strip().lower()
    if sort not in ("newest", "downloads"):
        sort = "newest"
    inspect_id = request.args.get("inspect", type=int)

    rows = _query_scripts(db, q, cat, sort, author)
    agg = db.execute("SELECT COUNT(*) AS cnt, COALESCE(SUM(downloads), 0) AS dl FROM scripts").fetchone()
    cat_counts = _script_category_counts(db)
    return render_template(
        "scripts.html",
        scripts=rows,
        q=q,
        active_category=cat,
        active_author=author,
        active_sort=sort,
        inspect_id=inspect_id,
        total_count=agg["cnt"],
        total_downloads=agg["dl"],
        category_counts=cat_counts,
        categories=SCRIPT_CATEGORIES,
    )


@app.route("/scripts/<int:script_id>/download")
def download_script(script_id: int):
    db = get_db()
    row = db.execute("SELECT * FROM scripts WHERE id = ?", (script_id,)).fetchone()
    if not row or not (SCRIPT_DIR / row["filename"]).is_file():
        abort(404)
    db.execute("UPDATE scripts SET downloads = downloads + 1 WHERE id = ?", (script_id,))
    db.commit()
    dl_name = f"{secure_filename(row['name']) or 'script'}_{row['version']}.zip"
    return send_from_directory(SCRIPT_DIR, row["filename"], as_attachment=True, download_name=dl_name)


@app.route("/scripts/<int:script_id>/update", methods=["POST"])
@login_required
def update_script(script_id: int):
    db = get_db()
    user = current_user()
    assert user is not None
    row = db.execute("SELECT * FROM scripts WHERE id = ?", (script_id,)).fetchone()
    if not row:
        abort(404)
    if user["role"] != "admin" and row["author_id"] != user["id"]:
        abort(403)

    name = request.form.get("name", "").strip() or row["name"]
    version = request.form.get("version", "").strip() or row["version"]
    category = request.form.get("category", "").strip() or row["category"]
    description = request.form.get("description", "").strip()
    upload = request.files.get("file")

    stored_name = row["filename"]
    digest = row["sha256"]
    size = row["size_bytes"]

    if upload and upload.filename:
        try:
            new_name, _ = safe_store_name(upload.filename, {".zip"})
        except ValueError as e:
            flash(str(e), "error")
            return redirect(safe_redirect_target("scripts"))
        dst = SCRIPT_DIR / new_name
        upload.save(dst)
        if not validate_zip_archive(dst):
            dst.unlink(missing_ok=True)
            flash("替换的压缩包无效，保留原版本未改动。", "error")
            return redirect(safe_redirect_target("scripts"))
        old_p = SCRIPT_DIR / row["filename"]
        if old_p.is_file():
            old_p.unlink()
        stored_name = new_name
        digest = sha256_of_file(dst)
        size = dst.stat().st_size

    db.execute(
        """
        UPDATE scripts
        SET name=?, version=?, category=?, description=?, filename=?, sha256=?, size_bytes=?, updated_at=?
        WHERE id=?
        """,
        (name[:60], version[:24], category[:20], description[:1000], stored_name, digest, size, int(time.time()), script_id),
    )
    db.commit()
    flash(f"脚本「{name}」已更新。", "ok")
    return redirect(safe_redirect_target("scripts"))


@app.route("/scripts/<int:script_id>/delete", methods=["POST"])
@login_required
def delete_script(script_id: int):
    db = get_db()
    user = current_user()
    assert user is not None
    row = db.execute("SELECT * FROM scripts WHERE id = ?", (script_id,)).fetchone()
    if not row:
        abort(404)
    if user["role"] != "admin" and row["author_id"] != user["id"]:
        abort(403)
    target = SCRIPT_DIR / row["filename"]
    if target.is_file():
        target.unlink()
    db.execute("DELETE FROM scripts WHERE id = ?", (script_id,))
    db.commit()
    flash(f"已删除脚本「{row['name']}」。", "ok")
    return redirect(safe_redirect_target("scripts"))


# ----------------- 扩展文件中心 -----------------

def _query_extensions(db: sqlite3.Connection, q: str, sort: str) -> list[sqlite3.Row]:
    sql = "SELECT * FROM extensions WHERE 1=1"
    params: list[Any] = []
    if q:
        sql += " AND (name LIKE ? OR slug LIKE ? OR description LIKE ?)"
        params.extend([f"%{q}%", f"%{q}%", f"%{q}%"])
    if sort == "downloads":
        sql += " ORDER BY downloads DESC, updated_at DESC, id DESC"
    elif sort == "size":
        sql += " ORDER BY size_bytes DESC, updated_at DESC, id DESC"
    else:
        sql += " ORDER BY updated_at DESC, id DESC"
    return db.execute(sql, params).fetchall()


@app.route("/extensions")
def extensions():
    db = get_db()
    q = request.args.get("q", "").strip()
    sort = request.args.get("sort", "newest").strip().lower()
    if sort not in ("newest", "downloads", "size"):
        sort = "newest"
    rows = _query_extensions(db, q, sort)
    agg = db.execute("SELECT COUNT(*) AS cnt, COALESCE(SUM(downloads), 0) AS dl FROM extensions").fetchone()
    return render_template(
        "extensions.html",
        extensions=rows,
        q=q,
        active_sort=sort,
        total_count=agg["cnt"],
        total_downloads=agg["dl"],
    )


@app.route("/extensions/<slug>/download")
@app.route("/api/v1/extensions/<slug>/download")
def download_extension(slug: str):
    db = get_db()
    row = db.execute("SELECT * FROM extensions WHERE slug = ?", (slug,)).fetchone()
    if not row or not (EXT_DIR / row["filename"]).is_file():
        abort(404)
    db.execute("UPDATE extensions SET downloads = downloads + 1 WHERE id = ?", (row["id"],))
    db.commit()
    resp = send_from_directory(EXT_DIR, row["filename"], as_attachment=True, download_name=row["filename"])
    resp.headers["X-Checksum-SHA256"] = row["sha256"]
    return resp


# ----------------- 匿名留言与反馈中心 -----------------

GUESTBOOK_CATEGORIES = ["讨论", "Bug 反馈", "功能建议", "脚本求助"]
_last_post_by_ip: dict[str, float] = {}


def _query_guestbook(
    db: sqlite3.Connection,
    q: str,
    cat: str,
    replied_only: bool = False,
    limit: int = 100,
) -> list[sqlite3.Row]:
    sql = "SELECT * FROM guestbook WHERE 1=1"
    params: list[Any] = []
    if q:
        sql += " AND (nickname LIKE ? OR message LIKE ? OR admin_reply LIKE ?)"
        params.extend([f"%{q}%", f"%{q}%", f"%{q}%"])
    if cat in GUESTBOOK_CATEGORIES:
        sql += " AND category = ?"
        params.append(cat)
    if replied_only:
        sql += " AND admin_reply != ''"
    sql += " ORDER BY id DESC LIMIT ?"
    params.append(max(1, min(int(limit), 200)))
    return db.execute(sql, params).fetchall()


@app.route("/guestbook", methods=["GET", "POST"])
def guestbook():
    db = get_db()
    if request.method == "POST":
        ip = request.headers.get("X-Forwarded-For", request.remote_addr or "").split(",")[0].strip()
        now_f = time.time()
        # 清理 1 小时以上的限流缓存，避免内存持续增长
        if len(_last_post_by_ip) > 512:
            cutoff = now_f - 3600
            for k in [k for k, v in _last_post_by_ip.items() if v < cutoff]:
                _last_post_by_ip.pop(k, None)

        user = current_user()
        default_nick = user["username"] if user else "匿名用户"
        raw_nick = request.form.get("nickname", "").strip()
        nickname = raw_nick or default_nick
        contact = request.form.get("contact", "").strip()
        category = request.form.get("category", "讨论").strip()
        if category not in GUESTBOOK_CATEGORIES:
            category = "讨论"
        message = request.form.get("message", "").strip()

        def _save_draft() -> None:
            session["gb_draft"] = {
                "nickname": raw_nick[:32],
                "contact": contact[:80],
                "category": category,
                "message": message[:1000],
            }

        wait_sec = 10 - (now_f - _last_post_by_ip.get(ip, 0))
        if wait_sec > 0:
            _save_draft()
            flash(f"发言太频繁，请等待 {max(1, int(wait_sec) + 1)} 秒后再提交（已为你保留草稿）。", "warn")
            return redirect(url_for("guestbook"))

        if not message:
            _save_draft()
            flash("请输入留言内容后再提交。", "error")
            return redirect(url_for("guestbook"))
        if len(message) > 1000:
            _save_draft()
            flash("留言内容请控制在 1000 字以内。", "error")
            return redirect(url_for("guestbook"))

        _last_post_by_ip[ip] = now_f
        ip_hash = hashlib.sha256(ip.encode("utf-8")).hexdigest()[:12]
        db.execute(
            "INSERT INTO guestbook (nickname, contact, category, message, ip_hash, user_id, created_at) VALUES (?, ?, ?, ?, ?, ?, ?)",
            (nickname[:32], contact[:80], category, message, ip_hash, user["id"] if user else None, int(now_f)),
        )
        db.commit()
        session.pop("gb_draft", None)
        flash("留言已发布。", "ok")
        return redirect(url_for("guestbook"))

    q = request.args.get("q", "").strip()
    cat = request.args.get("category", "").strip()
    if cat not in GUESTBOOK_CATEGORIES:
        cat = ""
    replied_only = request.args.get("replied", "").strip() == "1"
    rows = _query_guestbook(db, q, cat, replied_only)
    agg = db.execute(
        "SELECT COUNT(*) AS cnt, SUM(CASE WHEN admin_reply != '' THEN 1 ELSE 0 END) AS rep FROM guestbook"
    ).fetchone()
    draft = session.pop("gb_draft", None) or {}
    return render_template(
        "guestbook.html",
        messages=rows,
        categories=GUESTBOOK_CATEGORIES,
        q=q,
        active_category=cat,
        replied_only=replied_only,
        total_count=agg["cnt"] or 0,
        replied_count=agg["rep"] or 0,
        draft=draft,
    )


@app.route("/guestbook/<int:msg_id>/reply", methods=["POST"])
@admin_required
def reply_message(msg_id: int):
    db = get_db()
    user = current_user()
    assert user is not None
    row = db.execute("SELECT id FROM guestbook WHERE id = ?", (msg_id,)).fetchone()
    if not row:
        abort(404)
    reply_text = request.form.get("admin_reply", "").strip()[:1000]
    if reply_text:
        db.execute(
            "UPDATE guestbook SET admin_reply = ?, replied_at = ?, replied_by = ? WHERE id = ?",
            (reply_text, int(time.time()), user["username"], msg_id),
        )
        flash("官方回复已保存。", "ok")
    else:
        db.execute(
            "UPDATE guestbook SET admin_reply = '', replied_at = 0, replied_by = '' WHERE id = ?",
            (msg_id,),
        )
        flash("已清空该条留言的官方回复。", "ok")
    db.commit()
    return redirect(safe_redirect_target("guestbook"))


@app.route("/api/v1/guestbook")
def api_guestbook():
    db = get_db()
    q = request.args.get("q", "").strip()
    cat = request.args.get("category", "").strip()
    if cat not in GUESTBOOK_CATEGORIES:
        cat = ""
    replied_only = request.args.get("replied", "").strip() == "1"
    rows = _query_guestbook(db, q, cat, replied_only)
    agg = db.execute(
        "SELECT COUNT(*) AS cnt, SUM(CASE WHEN admin_reply != '' THEN 1 ELSE 0 END) AS rep FROM guestbook"
    ).fetchone()
    return jsonify({
        "total": len(rows),
        "totalAll": agg["cnt"] or 0,
        "repliedCount": agg["rep"] or 0,
        "messages": [
            {
                "id": r["id"],
                "nickname": r["nickname"],
                "category": r["category"] or "讨论",
                "message": r["message"],
                "createdAt": r["created_at"],
                "adminReply": r["admin_reply"] or "",
                "repliedAt": r["replied_at"] or 0,
                "repliedBy": r["replied_by"] or "",
            }
            for r in rows
        ],
    })


@app.route("/guestbook/<int:msg_id>/delete", methods=["POST"])
@login_required
def delete_message(msg_id: int):
    db = get_db()
    user = current_user()
    assert user is not None
    row = db.execute("SELECT * FROM guestbook WHERE id = ?", (msg_id,)).fetchone()
    if not row:
        abort(404)
    if user["role"] != "admin" and row["user_id"] != user["id"]:
        abort(403)
    db.execute("DELETE FROM guestbook WHERE id = ?", (msg_id,))
    db.commit()
    flash("已删除留言。", "ok")
    return redirect(safe_redirect_target("guestbook"))


# ----------------- 后台管理中心 -----------------

def _format_uptime(seconds: int) -> str:
    secs = max(0, int(seconds))
    days, rem = divmod(secs, 86400)
    hours, rem = divmod(rem, 3600)
    minutes = rem // 60
    if days > 0:
        return f"{days} 天 {hours} 小时"
    if hours > 0:
        return f"{hours} 小时 {minutes} 分钟"
    if minutes > 0:
        return f"{minutes} 分钟"
    return "< 1 分钟"


def _system_health(db: sqlite3.Connection) -> dict[str, Any]:
    db_size = 0
    for suffix in ("", "-wal", "-shm"):
        p = Path(f"{DB_PATH}{suffix}")
        try:
            if p.exists():
                db_size += p.stat().st_size
        except OSError:
            pass

    journal_mode = "UNKNOWN"
    try:
        row = db.execute("PRAGMA journal_mode").fetchone()
        if row and row[0]:
            journal_mode = str(row[0]).upper()
    except sqlite3.Error:
        pass

    disk_free = 0
    disk_total = 0
    disk_used_pct = 0.0
    try:
        target_dir = DATA_DIR if DATA_DIR.exists() else BASE_DIR
        usage = shutil.disk_usage(target_dir)
        disk_free = usage.free
        disk_total = usage.total
        disk_used_pct = round((usage.used / usage.total) * 100, 1) if usage.total > 0 else 0.0
    except OSError:
        pass

    uptime_secs = max(0, int(time.time()) - APP_STARTED_AT)
    return {
        "db_size_bytes": db_size,
        "db_size_formatted": format_size(db_size),
        "journal_mode": journal_mode,
        "sqlite_version": sqlite3.sqlite_version,
        "python_version": platform.python_version(),
        "uptime_seconds": uptime_secs,
        "uptime_formatted": _format_uptime(uptime_secs),
        "max_upload_mb": MAX_UPLOAD_MB,
        "disk_free_bytes": disk_free,
        "disk_free_formatted": format_size(disk_free),
        "disk_total_formatted": format_size(disk_total),
        "disk_used_pct": disk_used_pct,
        "disk_warn": disk_used_pct >= 85.0,
    }


def _admin_metrics(db: sqlite3.Connection) -> dict[str, Any]:
    apk_agg = db.execute(
        "SELECT COUNT(*) AS cnt, COALESCE(SUM(downloads), 0) AS dl, COALESCE(SUM(size_bytes), 0) AS sz FROM apks"
    ).fetchone()
    ext_agg = db.execute(
        "SELECT COUNT(*) AS cnt, COALESCE(SUM(downloads), 0) AS dl, COALESCE(SUM(size_bytes), 0) AS sz FROM extensions"
    ).fetchone()
    scr_agg = db.execute(
        "SELECT COUNT(*) AS cnt, COALESCE(SUM(downloads), 0) AS dl, COALESCE(SUM(size_bytes), 0) AS sz FROM scripts"
    ).fetchone()
    gb_agg = db.execute(
        "SELECT COUNT(*) AS cnt, COALESCE(SUM(CASE WHEN admin_reply = '' OR admin_reply IS NULL THEN 1 ELSE 0 END), 0) AS pending FROM guestbook"
    ).fetchone()
    tok_cnt = db.execute("SELECT COUNT(*) FROM api_tokens").fetchone()[0]
    usr_cnt = db.execute("SELECT COUNT(*) FROM users").fetchone()[0]

    apk_sz = apk_agg["sz"] or 0
    ext_sz = ext_agg["sz"] or 0
    scr_sz = scr_agg["sz"] or 0
    total_downloads = (apk_agg["dl"] or 0) + (ext_agg["dl"] or 0) + (scr_agg["dl"] or 0)
    total_storage = apk_sz + ext_sz + scr_sz

    def _pct(val: int) -> float:
        return round((val / total_storage) * 100, 1) if total_storage > 0 else 0.0

    return {
        "total_downloads": total_downloads,
        "total_storage_bytes": total_storage,
        "total_storage_formatted": format_size(total_storage),
        "storage_breakdown": {
            "apks": {"bytes": apk_sz, "formatted": format_size(apk_sz), "pct": _pct(apk_sz)},
            "extensions": {"bytes": ext_sz, "formatted": format_size(ext_sz), "pct": _pct(ext_sz)},
            "scripts": {"bytes": scr_sz, "formatted": format_size(scr_sz), "pct": _pct(scr_sz)},
        },
        "pending_guestbook": gb_agg["pending"] or 0,
        "counts": {
            "apks": apk_agg["cnt"] or 0,
            "extensions": ext_agg["cnt"] or 0,
            "scripts": scr_agg["cnt"] or 0,
            "guestbook": gb_agg["cnt"] or 0,
            "tokens": tok_cnt or 0,
            "users": usr_cnt or 0,
        },
        "system": _system_health(db),
    }


@app.route("/admin")
@admin_required
def admin():
    db = get_db()
    tab = request.args.get("tab", "apks").strip().lower()
    if tab not in ("apks", "extensions", "scripts", "guestbook", "tokens", "users"):
        tab = "apks"
    new_token_once = session.pop("new_token_once", None)
    return render_template(
        "admin.html",
        active_tab=tab,
        new_token_once=new_token_once,
        admin_metrics=_admin_metrics(db),
        apks=db.execute("SELECT * FROM apks ORDER BY id DESC").fetchall(),
        extensions=db.execute("SELECT * FROM extensions ORDER BY updated_at DESC").fetchall(),
        scripts=db.execute("SELECT * FROM scripts ORDER BY updated_at DESC").fetchall(),
        messages=db.execute("SELECT * FROM guestbook ORDER BY id DESC LIMIT 50").fetchall(),
        tokens=db.execute("SELECT id, label, token_prefix, created_at FROM api_tokens ORDER BY id DESC").fetchall(),
        users=db.execute("SELECT id, username, role, created_at FROM users ORDER BY id ASC").fetchall(),
    )


@app.route("/api/v1/admin/overview")
@admin_required
def api_admin_overview():
    db = get_db()
    m = _admin_metrics(db)
    return jsonify({
        "totalDownloads": m["total_downloads"],
        "totalStorageBytes": m["total_storage_bytes"],
        "totalStorageFormatted": m["total_storage_formatted"],
        "storageBreakdown": m["storage_breakdown"],
        "pendingGuestbook": m["pending_guestbook"],
        "counts": m["counts"],
        "system": m["system"],
    })


@app.route("/admin/upload/apk", methods=["POST"])
@admin_required
def admin_upload_apk():
    version = request.form.get("version", "").strip()
    abi = request.form.get("abi", "arm64-v8a").strip() or "arm64-v8a"
    build_type = request.form.get("build_type", "release").strip() or "release"
    changelog = request.form.get("changelog", "").strip()
    upload = request.files.get("file")

    if not version or not upload or not upload.filename:
        flash("请填写版本号并选择 APK 安装包文件。", "error")
        return redirect(url_for("admin", tab="apks"))

    try:
        stored_name, _ = safe_store_name(upload.filename, {".apk", ".zip"})
    except ValueError as e:
        flash(str(e), "error")
        return redirect(url_for("admin", tab="apks"))

    dst = APK_DIR / stored_name
    upload.save(dst)
    if not zipfile.is_zipfile(dst):
        dst.unlink(missing_ok=True)
        flash("上传的文件不是有效的 APK/ZIP 安装包，请检查后重试。", "error")
        return redirect(url_for("admin", tab="apks"))

    digest = sha256_of_file(dst)
    size = dst.stat().st_size

    db = get_db()
    db.execute("UPDATE apks SET is_latest = 0")
    db.execute(
        """
        INSERT INTO apks (version, abi, build_type, filename, changelog, sha256, size_bytes, is_latest, created_at)
        VALUES (?, ?, ?, ?, ?, ?, ?, 1, ?)
        """,
        (version[:32], abi[:24], build_type[:16], stored_name, changelog[:1000], digest, size, int(time.time())),
    )
    db.commit()
    flash(f"APK v{version}（{abi}）已上传并设为最新版本。", "ok")
    return redirect(url_for("admin", tab="apks"))


@app.route("/admin/apk/<int:apk_id>/set-latest", methods=["POST"])
@admin_required
def admin_set_latest_apk(apk_id: int):
    db = get_db()
    row = db.execute("SELECT id, version FROM apks WHERE id = ?", (apk_id,)).fetchone()
    if not row:
        abort(404)
    db.execute("UPDATE apks SET is_latest = 0")
    db.execute("UPDATE apks SET is_latest = 1 WHERE id = ?", (apk_id,))
    db.commit()
    flash(f"已将 v{row['version']} 设为默认下载的最新版本。", "ok")
    return redirect(url_for("admin", tab="apks"))


@app.route("/admin/apk/<int:apk_id>/delete", methods=["POST"])
@admin_required
def admin_delete_apk(apk_id: int):
    db = get_db()
    row = db.execute("SELECT * FROM apks WHERE id = ?", (apk_id,)).fetchone()
    if row:
        p = APK_DIR / row["filename"]
        if p.is_file():
            p.unlink()
        db.execute("DELETE FROM apks WHERE id = ?", (apk_id,))
        if row["is_latest"]:
            prev = db.execute("SELECT id FROM apks ORDER BY id DESC LIMIT 1").fetchone()
            if prev:
                db.execute("UPDATE apks SET is_latest = 1 WHERE id = ?", (prev["id"],))
        db.commit()
        flash(f"已删除 APK v{row['version']}。", "ok")
    return redirect(url_for("admin", tab="apks"))


@app.route("/admin/upload/extension", methods=["POST"])
@admin_required
def admin_upload_extension():
    slug = sanitize_slug(request.form.get("slug", ""))
    name = request.form.get("name", "").strip() or slug
    version = request.form.get("version", "1.0.0").strip() or "1.0.0"
    description = request.form.get("description", "").strip()
    upload = request.files.get("file")

    if not upload or not upload.filename:
        flash("请选择要上传的扩展文件。", "error")
        return redirect(url_for("admin", tab="extensions"))

    stored_name, _ = safe_store_name(upload.filename)
    dst = EXT_DIR / stored_name
    upload.save(dst)
    digest = sha256_of_file(dst)
    size = dst.stat().st_size
    now = int(time.time())

    db = get_db()
    old = db.execute("SELECT filename FROM extensions WHERE slug = ?", (slug,)).fetchone()
    if old:
        old_file = EXT_DIR / old["filename"]
        if old_file.is_file():
            old_file.unlink()
        db.execute(
            """
            UPDATE extensions
            SET name=?, version=?, description=?, filename=?, sha256=?, size_bytes=?, updated_at=?
            WHERE slug=?
            """,
            (name[:60], version[:24], description[:500], stored_name, digest, size, now, slug),
        )
        flash(f"扩展「{name}」已覆盖更新为 v{version}。", "ok")
    else:
        db.execute(
            """
            INSERT INTO extensions (slug, name, version, description, filename, sha256, size_bytes, updated_at)
            VALUES (?, ?, ?, ?, ?, ?, ?, ?)
            """,
            (slug, name[:60], version[:24], description[:500], stored_name, digest, size, now),
        )
        flash(f"扩展「{name}」已上传（slug：{slug}）。", "ok")
    db.commit()
    return redirect(url_for("admin", tab="extensions"))


@app.route("/admin/extension/<int:ext_id>/delete", methods=["POST"])
@admin_required
def admin_delete_extension(ext_id: int):
    db = get_db()
    row = db.execute("SELECT * FROM extensions WHERE id = ?", (ext_id,)).fetchone()
    if row:
        p = EXT_DIR / row["filename"]
        if p.is_file():
            p.unlink()
        db.execute("DELETE FROM extensions WHERE id = ?", (ext_id,))
        db.commit()
        flash(f"已删除扩展「{row['name']}」。", "ok")
    return redirect(url_for("admin", tab="extensions"))


@app.route("/admin/tokens/create", methods=["POST"])
@admin_required
def admin_create_token():
    label = request.form.get("label", "上传令牌").strip()[:40] or "上传令牌"
    raw = "mc_" + secrets.token_urlsafe(24)
    t_hash = hashlib.sha256(raw.encode("utf-8")).hexdigest()
    db = get_db()
    db.execute(
        "INSERT INTO api_tokens (label, token_hash, token_prefix, created_at) VALUES (?, ?, ?, ?)",
        (label, t_hash, raw[:8] + "…", int(time.time())),
    )
    db.commit()
    session["new_token_once"] = {"label": label, "raw": raw}
    flash("新令牌已生成，请在下方高亮区域立即复制保存（刷新页面后不再展示明文）。", "ok")
    return redirect(url_for("admin", tab="tokens"))


@app.route("/admin/tokens/<int:token_id>/delete", methods=["POST"])
@admin_required
def admin_delete_token(token_id: int):
    db = get_db()
    db.execute("DELETE FROM api_tokens WHERE id = ?", (token_id,))
    db.commit()
    flash("已吊销该上传令牌。", "ok")
    return redirect(url_for("admin", tab="tokens"))


@app.route("/admin/users/<int:user_id>/role", methods=["POST"])
@admin_required
def admin_toggle_user_role(user_id: int):
    db = get_db()
    me = current_user()
    assert me is not None
    if user_id == me["id"]:
        flash("不能修改当前登录管理员自身的角色。", "warn")
        return redirect(url_for("admin", tab="users"))
    target = db.execute("SELECT id, username, role FROM users WHERE id = ?", (user_id,)).fetchone()
    if not target:
        abort(404)
    new_role = "user" if target["role"] == "admin" else "admin"
    db.execute("UPDATE users SET role = ? WHERE id = ?", (new_role, user_id))
    db.commit()
    flash(f"已将用户「{target['username']}」角色调整为 {new_role}。", "ok")
    return redirect(url_for("admin", tab="users"))


@app.route("/admin/users/<int:user_id>/delete", methods=["POST"])
@admin_required
def admin_delete_user(user_id: int):
    db = get_db()
    me = current_user()
    assert me is not None
    if user_id == me["id"]:
        flash("如需注销当前账号，请前往「账号设置」页面操作。", "warn")
        return redirect(url_for("admin", tab="users"))
    target = db.execute("SELECT id, username FROM users WHERE id = ?", (user_id,)).fetchone()
    if target:
        db.execute("DELETE FROM users WHERE id = ?", (user_id,))
        db.commit()
        flash(f"已删除用户「{target['username']}」。", "ok")
    return redirect(url_for("admin", tab="users"))


# ----------------- JSON API（客户端拉取 + 令牌上传/删除闭环） -----------------

@app.route("/api/v1/latest-apk")
def api_latest_apk():
    db = get_db()
    abi = request.args.get("abi", "").strip()
    if abi:
        row = db.execute(
            "SELECT * FROM apks WHERE abi = ? ORDER BY is_latest DESC, id DESC LIMIT 1",
            (abi,),
        ).fetchone()
    else:
        row = db.execute("SELECT * FROM apks WHERE is_latest = 1 ORDER BY id DESC LIMIT 1").fetchone()
    if not row:
        return jsonify({"error": "no_apk"}), 404
    return jsonify({
        "id": row["id"],
        "version": row["version"],
        "abi": row["abi"],
        "buildType": row["build_type"],
        "changelog": row["changelog"],
        "sha256": row["sha256"],
        "sizeBytes": row["size_bytes"],
        "downloads": row["downloads"],
        "downloadUrl": url_for("download_apk", apk_id=row["id"], _external=True),
        "createdAt": row["created_at"],
    })


@app.route("/api/v1/apks")
def api_apks():
    db = get_db()
    q = request.args.get("q", "").strip()
    abi = request.args.get("abi", "").strip()
    build_type = request.args.get("build_type", "").strip().lower()
    if build_type not in ("release", "debug"):
        build_type = ""
    sort = request.args.get("sort", "newest").strip().lower()
    if sort not in ("newest", "downloads"):
        sort = "newest"

    rows = _query_apks(db, q, abi, build_type, sort)
    agg = db.execute("SELECT COUNT(*) AS cnt, COALESCE(SUM(downloads), 0) AS dl FROM apks").fetchone()
    latest = db.execute("SELECT id FROM apks WHERE is_latest = 1 ORDER BY id DESC LIMIT 1").fetchone()
    return jsonify({
        "total": len(rows),
        "totalAll": agg["cnt"],
        "totalDownloads": agg["dl"],
        "latestId": latest["id"] if latest else None,
        "apks": [
            {
                "id": r["id"],
                "version": r["version"],
                "abi": r["abi"],
                "buildType": r["build_type"],
                "filename": r["filename"],
                "changelog": r["changelog"],
                "sha256": r["sha256"],
                "sizeBytes": r["size_bytes"],
                "downloads": r["downloads"],
                "isLatest": bool(r["is_latest"]),
                "downloadUrl": url_for("download_apk", apk_id=r["id"], _external=True),
                "createdAt": r["created_at"],
            }
            for r in rows
        ],
    })


@app.route("/api/v1/scripts")
def api_scripts():
    db = get_db()
    q = request.args.get("q", "").strip()
    cat = request.args.get("category", "").strip()
    author = request.args.get("author", "").strip()
    sort = request.args.get("sort", "newest").strip().lower()
    if sort not in ("newest", "downloads"):
        sort = "newest"
    rows = _query_scripts(db, q, cat, sort, author)
    agg = db.execute("SELECT COUNT(*) AS cnt, COALESCE(SUM(downloads), 0) AS dl FROM scripts").fetchone()
    return jsonify({
        "total": len(rows),
        "totalAll": agg["cnt"] or 0,
        "totalDownloads": agg["dl"] or 0,
        "categoryCounts": _script_category_counts(db),
        "scripts": [
            {
                "id": r["id"],
                "name": r["name"],
                "version": r["version"],
                "category": r["category"],
                "description": r["description"],
                "author": r["author_name"],
                "sha256": r["sha256"],
                "sizeBytes": r["size_bytes"],
                "downloads": r["downloads"],
                "downloadUrl": url_for("download_script", script_id=r["id"], _external=True),
                "inspectUrl": url_for("api_script_inspect", script_id=r["id"], _external=True),
                "updatedAt": r["updated_at"],
            }
            for r in rows
        ]
    })


@app.route("/api/v1/scripts/<int:script_id>/inspect")
def api_script_inspect(script_id: int):
    db = get_db()
    row = db.execute("SELECT * FROM scripts WHERE id = ?", (script_id,)).fetchone()
    if not row:
        return jsonify({"error": "not_found", "message": "脚本不存在或已被删除。"}), 404
    zip_path = SCRIPT_DIR / row["filename"]
    if not zip_path.is_file():
        return jsonify({"error": "file_missing", "message": "磁盘中的脚本压缩包已缺失，请联系作者或管理员重新上传。"}), 404
    try:
        archive = _inspect_script_zip(zip_path)
    except (zipfile.BadZipFile, OSError):
        return jsonify({"error": "corrupted_archive", "message": "该脚本压缩包已损坏，无法解析目录结构。"}), 422

    return jsonify({
        "script": {
            "id": row["id"],
            "name": row["name"],
            "version": row["version"],
            "category": row["category"],
            "description": row["description"],
            "author": row["author_name"],
            "sha256": row["sha256"],
            "sizeBytes": row["size_bytes"],
            "downloads": row["downloads"],
            "updatedAt": row["updated_at"],
            "downloadUrl": url_for("download_script", script_id=row["id"], _external=True),
        },
        "archive": archive,
    })


@app.route("/api/v1/scripts/<int:script_id>/file")
def api_script_file(script_id: int):
    member_path = request.args.get("path", "").strip()
    if not _is_safe_zip_member(member_path):
        return jsonify({"error": "invalid_path", "message": "无效的文件路径。"}), 400
    db = get_db()
    row = db.execute("SELECT * FROM scripts WHERE id = ?", (script_id,)).fetchone()
    if not row:
        return jsonify({"error": "not_found", "message": "脚本不存在或已被删除。"}), 404
    zip_path = SCRIPT_DIR / row["filename"]
    if not zip_path.is_file():
        return jsonify({"error": "file_missing", "message": "磁盘中的脚本压缩包已缺失。"}), 404
    kind, previewable = _classify_zip_entry(member_path)
    if not previewable:
        return jsonify({
            "path": member_path,
            "kind": kind,
            "isBinary": True,
            "reason": "unsupported_type",
            "content": "",
            "truncated": False,
        })
    try:
        with zipfile.ZipFile(zip_path, "r") as zf:
            if member_path not in zf.namelist():
                return jsonify({"error": "member_not_found", "message": "压缩包中不存在该文件。"}), 404
            preview = _read_zip_text_preview(zf, member_path)
            preview["kind"] = kind
            return jsonify(preview)
    except (zipfile.BadZipFile, OSError):
        return jsonify({"error": "corrupted_archive", "message": "压缩包已损坏，无法读取文件内容。"}), 422


@app.route("/api/v1/extensions")
def api_extensions():
    db = get_db()
    q = request.args.get("q", "").strip()
    sort = request.args.get("sort", "newest").strip().lower()
    if sort not in ("newest", "downloads", "size"):
        sort = "newest"
    rows = _query_extensions(db, q, sort)
    agg = db.execute("SELECT COUNT(*) AS cnt, COALESCE(SUM(downloads), 0) AS dl FROM extensions").fetchone()
    return jsonify({
        "total": len(rows),
        "totalAll": agg["cnt"],
        "totalDownloads": agg["dl"],
        "extensions": [
            {
                "slug": r["slug"],
                "name": r["name"],
                "version": r["version"],
                "description": r["description"],
                "filename": r["filename"],
                "sha256": r["sha256"],
                "sizeBytes": r["size_bytes"],
                "downloads": r["downloads"],
                "metaUrl": url_for("api_extension_detail", slug=r["slug"], _external=True),
                "downloadUrl": url_for("download_extension", slug=r["slug"], _external=True),
                "updatedAt": r["updated_at"],
            }
            for r in rows
        ],
    })


@app.route("/api/v1/extensions/<slug>")
def api_extension_detail(slug: str):
    row = get_db().execute("SELECT * FROM extensions WHERE slug = ?", (slug,)).fetchone()
    if not row:
        return jsonify({"error": "not_found", "message": "扩展资源不存在。"}), 404
    return jsonify({
        "slug": row["slug"],
        "name": row["name"],
        "version": row["version"],
        "description": row["description"],
        "filename": row["filename"],
        "sha256": row["sha256"],
        "sizeBytes": row["size_bytes"],
        "downloads": row["downloads"],
        "downloadUrl": url_for("download_extension", slug=row["slug"], _external=True),
        "updatedAt": row["updated_at"],
    })


def _search_all(db: sqlite3.Connection, q: str, limit: int = 5) -> dict[str, Any]:
    kw = q.strip()[:80]
    lim = max(1, min(int(limit), 10))
    if not kw:
        return {"query": "", "total": 0, "apks": [], "scripts": [], "extensions": []}

    like = f"%{kw}%"
    apks = db.execute(
        """
        SELECT id, version, abi, build_type, changelog, size_bytes, downloads, is_latest, created_at
        FROM apks
        WHERE version LIKE ? OR changelog LIKE ? OR abi LIKE ?
        ORDER BY is_latest DESC, id DESC
        LIMIT ?
        """,
        (like, like, like, lim),
    ).fetchall()
    scripts_rows = db.execute(
        """
        SELECT id, name, version, category, description, author_name, size_bytes, downloads, updated_at
        FROM scripts
        WHERE name LIKE ? OR description LIKE ? OR author_name LIKE ? OR category LIKE ?
        ORDER BY downloads DESC, updated_at DESC, id DESC
        LIMIT ?
        """,
        (like, like, like, like, lim),
    ).fetchall()
    exts = db.execute(
        """
        SELECT id, slug, name, version, description, size_bytes, downloads, updated_at
        FROM extensions
        WHERE name LIKE ? OR slug LIKE ? OR description LIKE ?
        ORDER BY updated_at DESC, id DESC
        LIMIT ?
        """,
        (like, like, like, lim),
    ).fetchall()

    return {
        "query": kw,
        "total": len(apks) + len(scripts_rows) + len(exts),
        "apks": [
            {
                "id": r["id"],
                "version": r["version"],
                "abi": r["abi"],
                "buildType": r["build_type"],
                "changelog": r["changelog"],
                "sizeBytes": r["size_bytes"],
                "downloads": r["downloads"],
                "isLatest": bool(r["is_latest"]),
                "createdAt": r["created_at"],
                "pageUrl": url_for("releases", _anchor=f"release-{r['id']}"),
                "downloadUrl": url_for("download_apk", apk_id=r["id"]),
            }
            for r in apks
        ],
        "scripts": [
            {
                "id": r["id"],
                "name": r["name"],
                "version": r["version"],
                "category": r["category"],
                "description": r["description"],
                "author": r["author_name"],
                "sizeBytes": r["size_bytes"],
                "downloads": r["downloads"],
                "updatedAt": r["updated_at"],
                "pageUrl": url_for("scripts", inspect=r["id"]),
                "downloadUrl": url_for("download_script", script_id=r["id"]),
            }
            for r in scripts_rows
        ],
        "extensions": [
            {
                "slug": r["slug"],
                "name": r["name"],
                "version": r["version"],
                "description": r["description"],
                "sizeBytes": r["size_bytes"],
                "downloads": r["downloads"],
                "updatedAt": r["updated_at"],
                "pageUrl": url_for("extensions", _anchor=f"ext-{r['slug']}"),
                "downloadUrl": url_for("download_extension", slug=r["slug"]),
            }
            for r in exts
        ],
    }


@app.route("/api/v1/search")
def api_search():
    q = request.args.get("q", "").strip()
    limit = request.args.get("limit", default=5, type=int) or 5
    return jsonify(_search_all(get_db(), q, limit))


def _api_admin_authorized() -> bool:
    user = current_user()
    return bool((user and user["role"] == "admin") or has_valid_api_token())


@app.route("/api/v1/admin/upload", methods=["POST"])
def api_admin_upload():
    if not _api_admin_authorized():
        return jsonify({"error": "unauthorized"}), 401

    kind = request.form.get("kind", "").strip().lower()
    upload = request.files.get("file")
    if not upload or not upload.filename:
        return jsonify({"error": "missing_file"}), 400

    db = get_db()
    now = int(time.time())
    if kind == "apk":
        version = request.form.get("version", "").strip()
        if not version:
            return jsonify({"error": "missing_version"}), 400
        abi = request.form.get("abi", "arm64-v8a").strip() or "arm64-v8a"
        build_type = request.form.get("build_type", "release").strip() or "release"
        changelog = request.form.get("changelog", "").strip()
        try:
            stored_name, _ = safe_store_name(upload.filename, {".apk", ".zip"})
        except ValueError as e:
            return jsonify({"error": "invalid_file_type", "detail": str(e)}), 400
        dst = APK_DIR / stored_name
        upload.save(dst)
        if not zipfile.is_zipfile(dst):
            dst.unlink(missing_ok=True)
            return jsonify({"error": "invalid_apk_archive"}), 400
        digest = sha256_of_file(dst)
        size = dst.stat().st_size
        db.execute("UPDATE apks SET is_latest = 0")
        cur = db.execute(
            "INSERT INTO apks (version, abi, build_type, filename, changelog, sha256, size_bytes, is_latest, created_at) VALUES (?, ?, ?, ?, ?, ?, ?, 1, ?)",
            (version[:32], abi[:24], build_type[:16], stored_name, changelog[:1000], digest, size, now),
        )
        db.commit()
        return jsonify({
            "ok": True,
            "kind": "apk",
            "id": cur.lastrowid,
            "version": version,
            "sha256": digest,
            "downloadUrl": url_for("download_apk", apk_id=cur.lastrowid, _external=True),
        })

    if kind == "extension":
        slug = sanitize_slug(request.form.get("slug", "") or Path(upload.filename).stem)
        name = request.form.get("name", slug).strip() or slug
        version = request.form.get("version", "1.0.0").strip() or "1.0.0"
        description = request.form.get("description", "").strip()
        stored_name, _ = safe_store_name(upload.filename)
        dst = EXT_DIR / stored_name
        upload.save(dst)
        digest = sha256_of_file(dst)
        size = dst.stat().st_size
        old = db.execute("SELECT filename FROM extensions WHERE slug = ?", (slug,)).fetchone()
        if old:
            old_p = EXT_DIR / old["filename"]
            if old_p.is_file():
                old_p.unlink()
            db.execute(
                "UPDATE extensions SET name=?, version=?, description=?, filename=?, sha256=?, size_bytes=?, updated_at=? WHERE slug=?",
                (name[:60], version[:24], description[:500], stored_name, digest, size, now, slug),
            )
        else:
            db.execute(
                "INSERT INTO extensions (slug, name, version, description, filename, sha256, size_bytes, updated_at) VALUES (?, ?, ?, ?, ?, ?, ?, ?)",
                (slug, name[:60], version[:24], description[:500], stored_name, digest, size, now),
            )
        db.commit()
        return jsonify({
            "ok": True,
            "kind": "extension",
            "slug": slug,
            "version": version,
            "sha256": digest,
            "downloadUrl": url_for("download_extension", slug=slug, _external=True),
        })

    if kind == "script":
        name = request.form.get("name", "").strip() or Path(upload.filename).stem
        version = request.form.get("version", "1.0.0").strip() or "1.0.0"
        category = request.form.get("category", "通用").strip() or "通用"
        description = request.form.get("description", "").strip()
        try:
            stored_name, _ = safe_store_name(upload.filename, {".zip"})
        except ValueError as e:
            return jsonify({"error": "invalid_file_type", "detail": str(e)}), 400
        dst = SCRIPT_DIR / stored_name
        upload.save(dst)
        if not validate_zip_archive(dst):
            dst.unlink(missing_ok=True)
            return jsonify({"error": "invalid_zip_archive"}), 400
        digest = sha256_of_file(dst)
        size = dst.stat().st_size
        cur = db.execute(
            "INSERT INTO scripts (name, version, category, description, filename, sha256, size_bytes, author_name, created_at, updated_at) VALUES (?, ?, ?, ?, ?, ?, ?, 'API', ?, ?)",
            (name[:60], version[:24], category[:20], description[:1000], stored_name, digest, size, now, now),
        )
        db.commit()
        return jsonify({
            "ok": True,
            "kind": "script",
            "id": cur.lastrowid,
            "sha256": digest,
            "downloadUrl": url_for("download_script", script_id=cur.lastrowid, _external=True),
        })

    return jsonify({"error": "invalid_kind", "allowed": ["apk", "extension", "script"]}), 400


@app.route("/api/v1/admin/apks/<int:apk_id>", methods=["DELETE"])
def api_admin_delete_apk(apk_id: int):
    if not _api_admin_authorized():
        return jsonify({"error": "unauthorized"}), 401
    db = get_db()
    row = db.execute("SELECT * FROM apks WHERE id = ?", (apk_id,)).fetchone()
    if not row:
        return jsonify({"error": "not_found"}), 404
    (APK_DIR / row["filename"]).unlink(missing_ok=True)
    db.execute("DELETE FROM apks WHERE id = ?", (apk_id,))
    if row["is_latest"]:
        prev = db.execute("SELECT id FROM apks ORDER BY id DESC LIMIT 1").fetchone()
        if prev:
            db.execute("UPDATE apks SET is_latest = 1 WHERE id = ?", (prev["id"],))
    db.commit()
    return jsonify({"ok": True, "deleted": apk_id})


@app.route("/api/v1/admin/extensions/<slug>", methods=["DELETE"])
def api_admin_delete_extension(slug: str):
    if not _api_admin_authorized():
        return jsonify({"error": "unauthorized"}), 401
    db = get_db()
    row = db.execute("SELECT * FROM extensions WHERE slug = ?", (slug,)).fetchone()
    if not row:
        return jsonify({"error": "not_found"}), 404
    (EXT_DIR / row["filename"]).unlink(missing_ok=True)
    db.execute("DELETE FROM extensions WHERE slug = ?", (slug,))
    db.commit()
    return jsonify({"ok": True, "deleted": slug})


@app.route("/api/v1/admin/scripts/<int:script_id>", methods=["DELETE"])
def api_admin_delete_script(script_id: int):
    if not _api_admin_authorized():
        return jsonify({"error": "unauthorized"}), 401
    db = get_db()
    row = db.execute("SELECT * FROM scripts WHERE id = ?", (script_id,)).fetchone()
    if not row:
        return jsonify({"error": "not_found"}), 404
    (SCRIPT_DIR / row["filename"]).unlink(missing_ok=True)
    db.execute("DELETE FROM scripts WHERE id = ?", (script_id,))
    db.commit()
    return jsonify({"ok": True, "deleted": script_id})




# ----------------- 站点元信息：Favicon / robots.txt / sitemap.xml -----------------

FAVICON_SVG = (
    '<svg xmlns="http://www.w3.org/2000/svg" viewBox="0 0 64 64" width="64" height="64">'
    '<rect width="64" height="64" rx="14" fill="#09090b"/>'
    '<path d="M32 14L48 48H40.6L37.2 40.4H26.8L23.4 48H16L32 14ZM32 24.4L29.1 34.4H34.9L32 24.4Z" fill="#fafafa"/>'
    '<circle cx="46" cy="18" r="4.5" fill="#22d3ee"/>'
    '</svg>'
)


@app.route("/favicon.svg")
@app.route("/favicon.ico")
def favicon_svg():
    return Response(
        FAVICON_SVG,
        mimetype="image/svg+xml",
        headers={"Cache-Control": "public, max-age=86400"},
    )


@app.route("/robots.txt")
def robots_txt():
    sitemap_url = url_for("sitemap_xml", _external=True)
    body = "\n".join([
        "User-agent: *",
        "Allow: /",
        "Disallow: /admin",
        "Disallow: /account",
        "Disallow: /login",
        "Disallow: /register",
        "Disallow: /api/",
        f"Sitemap: {sitemap_url}",
        "",
    ])
    return Response(
        body,
        mimetype="text/plain; charset=utf-8",
        headers={"Cache-Control": "public, max-age=3600"},
    )


@app.route("/sitemap.xml")
def sitemap_xml():
    db = get_db()

    def _iso_date(ts: int | None) -> str:
        val = ts if ts and ts > 0 else int(time.time())
        return datetime.fromtimestamp(val, tz=timezone.utc).strftime("%Y-%m-%d")

    apk_ts = db.execute("SELECT MAX(created_at) FROM apks").fetchone()[0]
    scr_ts = db.execute("SELECT MAX(updated_at) FROM scripts").fetchone()[0]
    ext_ts = db.execute("SELECT MAX(updated_at) FROM extensions").fetchone()[0]
    gb_ts = db.execute("SELECT MAX(created_at) FROM guestbook").fetchone()[0]
    home_ts = max([t for t in (apk_ts, scr_ts, ext_ts, gb_ts) if t] or [int(time.time())])

    entries = [
        (url_for("index", _external=True), _iso_date(home_ts), "daily", "1.0"),
        (url_for("releases", _external=True), _iso_date(apk_ts), "weekly", "0.9"),
        (url_for("scripts", _external=True), _iso_date(scr_ts), "daily", "0.9"),
        (url_for("extensions", _external=True), _iso_date(ext_ts), "weekly", "0.8"),
        (url_for("guestbook", _external=True), _iso_date(gb_ts), "daily", "0.7"),
    ]
    xml_parts = ['<?xml version="1.0" encoding="UTF-8"?>', '<urlset xmlns="http://www.sitemaps.org/schemas/sitemap/0.9">']
    for loc, lastmod, freq, prio in entries:
        xml_parts.append(
            f"  <url><loc>{xml_escape(loc)}</loc><lastmod>{lastmod}</lastmod>"
            f"<changefreq>{freq}</changefreq><priority>{prio}</priority></url>"
        )
    xml_parts.append("</urlset>")
    return Response(
        "\n".join(xml_parts) + "\n",
        mimetype="application/xml; charset=utf-8",
        headers={"Cache-Control": "public, max-age=1800"},
    )



@app.route("/releases/feed.xml")
def releases_feed_xml():
    db = get_db()
    rows = db.execute("SELECT * FROM apks ORDER BY id DESC LIMIT 30").fetchall()

    def _rfc3339(ts: int | None) -> str:
        val = ts if ts and ts > 0 else int(time.time())
        return datetime.fromtimestamp(val, tz=timezone.utc).strftime("%Y-%m-%dT%H:%M:%SZ")

    feed_url = url_for("releases_feed_xml", _external=True)
    releases_url = url_for("releases", _external=True)
    latest_ts = rows[0]["created_at"] if rows else int(time.time())

    parts = [
        '<?xml version="1.0" encoding="UTF-8"?>',
        '<feed xmlns="http://www.w3.org/2005/Atom">',
        '  <title>AutoLua 版本发布中心</title>',
        '  <subtitle>AutoLua 官方 APK 发行版本、更新日志与 SHA-256 校验订阅</subtitle>',
        f'  <id>{xml_escape(releases_url)}</id>',
        f'  <link href="{xml_escape(feed_url)}" rel="self" type="application/atom+xml"/>',
        f'  <link href="{xml_escape(releases_url)}" rel="alternate" type="text/html"/>',
        f'  <updated>{_rfc3339(latest_ts)}</updated>',
        '  <author><name>AutoLua</name></author>',
    ]
    for r in rows:
        entry_url = url_for("releases", _external=True, _anchor=f"release-{r['id']}")
        dl_url = url_for("download_apk", apk_id=r["id"], _external=True)
        is_zip = str(r["filename"] or "").lower().endswith(".zip")
        enc_type = "application/zip" if is_zip else "application/vnd.android.package-archive"
        title = f"AutoLua v{r['version']} ({r['abi']} · {r['build_type']})"
        summary_lines = [
            f"版本：v{r['version']} | 架构：{r['abi']} | 类型：{r['build_type']} | 大小：{format_size(r['size_bytes'])}",
            f"SHA-256：{r['sha256']}",
        ]
        if r["changelog"]:
            summary_lines.append("")
            summary_lines.append(r["changelog"])
        summary_text = "\n".join(summary_lines)
        parts.extend([
            "  <entry>",
            f"    <title>{xml_escape(title)}</title>",
            f"    <id>{xml_escape(entry_url)}</id>",
            f'    <link href="{xml_escape(entry_url)}" rel="alternate" type="text/html"/>',
            f'    <link href="{xml_escape(dl_url)}" rel="enclosure" type="{enc_type}" length="{int(r["size_bytes"] or 0)}"/>',
            f"    <updated>{_rfc3339(r['created_at'])}</updated>",
            f"    <summary>{xml_escape(summary_text)}</summary>",
            "  </entry>",
        ])
    parts.append("</feed>")
    return Response(
        "\n".join(parts) + "\n",
        mimetype="application/atom+xml; charset=utf-8",
        headers={"Cache-Control": "public, max-age=600"},
    )


@app.route("/scripts/feed.xml")
def scripts_feed_xml():
    db = get_db()
    cat = request.args.get("category", "").strip()
    active_cat = cat if cat in SCRIPT_CATEGORIES else ""

    if active_cat:
        rows = db.execute(
            "SELECT * FROM scripts WHERE category = ? ORDER BY updated_at DESC, id DESC LIMIT 30",
            (active_cat,),
        ).fetchall()
    else:
        rows = db.execute(
            "SELECT * FROM scripts ORDER BY updated_at DESC, id DESC LIMIT 30"
        ).fetchall()

    def _rfc3339(ts: int | None) -> str:
        val = ts if ts and ts > 0 else int(time.time())
        return datetime.fromtimestamp(val, tz=timezone.utc).strftime("%Y-%m-%dT%H:%M:%SZ")

    feed_url = url_for("scripts_feed_xml", category=active_cat or None, _external=True)
    scripts_url = url_for("scripts", category=active_cat or None, _external=True)
    latest_ts = rows[0]["updated_at"] if rows else int(time.time())
    feed_title = f"AutoLua 脚本广场 · {active_cat}" if active_cat else "AutoLua 脚本广场"
    feed_subtitle = (
        f"AutoLua 社区「{active_cat}」分类最新 Lua 脚本包更新订阅"
        if active_cat
        else "AutoLua 社区最新发布的 Lua 自动化脚本包与更新订阅"
    )

    parts = [
        '<?xml version="1.0" encoding="UTF-8"?>',
        '<feed xmlns="http://www.w3.org/2005/Atom">',
        f"  <title>{xml_escape(feed_title)}</title>",
        f"  <subtitle>{xml_escape(feed_subtitle)}</subtitle>",
        f"  <id>{xml_escape(scripts_url)}</id>",
        f'  <link href="{xml_escape(feed_url)}" rel="self" type="application/atom+xml"/>',
        f'  <link href="{xml_escape(scripts_url)}" rel="alternate" type="text/html"/>',
        f"  <updated>{_rfc3339(latest_ts)}</updated>",
        "  <author><name>AutoLua 社区</name></author>",
    ]
    for r in rows:
        entry_url = url_for("scripts", inspect=r["id"], _external=True)
        dl_url = url_for("download_script", script_id=r["id"], _external=True)
        cat_name = r["category"] or "通用"
        author_name = r["author_name"] or "匿名作者"
        title = f"{r['name']} v{r['version']} [{cat_name}]"
        summary_lines = [
            f"分类：{cat_name} | 版本：v{r['version']} | 作者：{author_name} | 大小：{format_size(r['size_bytes'])}",
        ]
        if r["description"]:
            summary_lines.append("")
            summary_lines.append(r["description"])
        summary_text = "\n".join(summary_lines)
        parts.extend([
            "  <entry>",
            f"    <title>{xml_escape(title)}</title>",
            f"    <id>{xml_escape(entry_url)}</id>",
            f'    <link href="{xml_escape(entry_url)}" rel="alternate" type="text/html"/>',
            f'    <link href="{xml_escape(dl_url)}" rel="enclosure" type="application/zip" length="{int(r["size_bytes"] or 0)}"/>',
            f'    <category term="{xml_escape(cat_name)}"/>',
            f"    <author><name>{xml_escape(author_name)}</name></author>",
            f"    <updated>{_rfc3339(r['updated_at'])}</updated>",
            f"    <summary>{xml_escape(summary_text)}</summary>",
            "  </entry>",
        ])
    parts.append("</feed>")
    return Response(
        "\n".join(parts) + "\n",
        mimetype="application/atom+xml; charset=utf-8",
        headers={"Cache-Control": "public, max-age=600"},
    )


if __name__ == "__main__":
    app.run(host="0.0.0.0", port=int(os.environ.get("PORT", "8080")), debug=False)
