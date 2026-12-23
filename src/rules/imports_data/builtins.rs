use std::collections::{HashMap, HashSet};
use std::sync::LazyLock;

// --- embedded lists (importdata.md) ---

const PY_STDLIB_RAW: &str =
    "__future__ __main__ _aix_support _ast _asyncio _bisect _blake2 _codecs _codecs_iso2022 \
_codecs_jp _codecs_kr _codecs_tw _collections _colorsys _compat_pickle _crypt _csv _ctypes \
_curses _curses_panel _dataclasses _dbm _decimal _elementtree _functools _gdbm _hashlib _heapq \
_imp _importlib _io _json _locale _lsprof _lzma _markupbase _md5 _mmap _multibytecodec \
_multiprocessing _opcode _operator _osx_support _overlapped _pickle _posixsubprocess _posixshmem \
_queue _random _readline _scproxy _select _selectors _sha1 _sha256 _sha3 _sha512 _signal _site \
_socket _sqlite3 _ssl _stat _statistics _string _strptime _struct _symtable _sysconfig \
_testbuffer _testcapi _testclinic _testhelp _testimportmultiple _testinternalcapi \
_testlimitedcapi _testmultiphase _thread _threading_local _tkinter _tracemalloc _warnings \
_weakref _weakrefset _winreg abc aifc argparse array ast asynchat asyncio asyncore atexit \
audioop base64 bdb binascii binhex bisect builtins bz2 cProfile calendar cgi cgitb chunk cmath \
cmd code codecs codeop collections colorsys compileall concurrent configparser contextlib \
contextvars copy copyreg crypt csv ctypes curses dataclasses datetime dbm decimal difflib dis \
distutils doctest dummy_threading email encodings enum errno faulthandler fcntl filecmp \
fileinput fnmatch ftplib functools gc getopt getpass gettext glob grp gzip hashlib heapq hmac \
html http idlelib imaplib imghdr imp importlib inspect io ipaddress itertools json keyword \
lib2to3 linecache locale logging lzma mailbox mailcap marshal math mimetypes mmap modulefinder \
msilib msvcrt multiprocessing netrc nis nntplib numbers operator optparse os ossaudiodev parser \
pathlib pdb pickle pickletools pipes pkgutil platform plistlib poplib posix posixpath pprint \
profile pstats pty pwd py_compile pyclbr pydoc pyexpat queue quopri random re readline reprlib \
resource rlcompleter runpy sched secrets select selectors shelve shlex shutil signal site smtpd \
smtplib sndhdr socket socketserver spwd sqlite3 ssl stat statistics string stringprep struct \
subprocess sunau symbol symtable sys sysconfig syslog tabnanny tarfile telnetlib tempfile \
termios test textwrap threading time timeit tkinter token tokenize trace traceback tracemalloc \
tty turtle types typing typing_extensions unicodedata unittest urllib uu uuid venv warnings \
wave weakref webbrowser winreg winsound wsgiref xdrlib xml xmlrpc zipapp zipfile zipimport zlib \
tomllib zoneinfo graphlib";

pub(super) static PY_STDLIB: LazyLock<HashSet<&'static str>> =
    LazyLock::new(|| PY_STDLIB_RAW.split_whitespace().collect());

// google-cloud is a sentinel for any google- dependency
pub(super) static PY_ALIASES: LazyLock<HashMap<&'static str, &'static str>> = LazyLock::new(|| {
    HashMap::from([
        ("PIL", "pillow"),
        ("cv2", "opencv-python"),
        ("sklearn", "scikit-learn"),
        ("bs4", "beautifulsoup4"),
        ("yaml", "PyYAML"),
        ("dotenv", "python-dotenv"),
        ("dateutil", "python-dateutil"),
        ("magic", "python-magic"),
        ("setuptools_scm", "setuptools-scm"),
        ("pkg_resources", "setuptools"),
        ("jwt", "PyJWT"),
        ("google", "google-cloud"),
    ])
});

const NODE_BUILTINS_RAW: &str =
    "assert buffer child_process cluster console crypto dgram dns domain \
events fs http http2 https inspector module net os path \
punycode querystring readline repl stream string_decoder sys timers \
tls trace_events tty url util v8 vm wasi worker_threads zlib";

pub(super) static NODE_BUILTINS: LazyLock<HashSet<&'static str>> = LazyLock::new(|| {
    let mut set: HashSet<&'static str> = NODE_BUILTINS_RAW.split_whitespace().collect();
    set.insert("fs/promises");
    set
});

pub(super) const RUST_BUILTINS: &[&str] = &["std", "core", "alloc", "proc_macro", "test"];
