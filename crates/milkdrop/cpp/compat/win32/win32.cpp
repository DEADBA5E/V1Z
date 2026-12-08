#include <dirent.h>
#include <fnmatch.h>
#ifdef __APPLE__
#include <mach-o/dyld.h>
#endif
#include <sys/stat.h>
#include <unistd.h>

#include <algorithm>
#include <climits>
#include <cstdlib>
#include <cwctype>
#include <string>
#include <vector>

#include <windows.h>

#undef min
#undef max
#undef swprintf
#undef vswprintf
#undef swscanf

static std::wstring posixFormat(const wchar_t *format) {
    std::wstring out;
    for (const wchar_t *p = format; *p; p++) {
        out += *p;
        if (*p != L'%')
            continue;
        if (p[1] == L'%') {
            out += *++p;
            continue;
        }
        while (p[1] && wcschr(L"-+ #0123456789.*", p[1]))
            out += *++p;
        bool narrow = false;
        if (p[1] == L'h') {
            narrow = true;
            p++;
        } else if (p[1] == L'w') {
            out += L'l';
            p++;
        } else if (p[1] == L'I' && p[2] == L'6' && p[3] == L'4') {
            out += L"ll";
            p += 3;
        } else {
            while (p[1] && wcschr(L"lLjzt", p[1]))
                out += *++p;
        }
        wchar_t conversion = *++p;
        if (!conversion)
            break;
        if (conversion == L's' || conversion == L'c') {
            if (!narrow && out.back() != L'l')
                out += L'l';
        } else if (conversion == L'S' || conversion == L'C') {
            conversion = static_cast<wchar_t>(towlower(conversion));
        } else if (narrow) {
            out += L'h';
        }
        out += conversion;
    }
    return out;
}

int md3_vswprintf(wchar_t *buffer, size_t count, const wchar_t *format, va_list args) {
    std::wstring fixed = posixFormat(format);
    int n = vswprintf(buffer, count, fixed.c_str(), args);
    if (n < 0 && count > 0)
        buffer[count - 1] = 0;
    return n;
}

int md3_swprintf(wchar_t *buffer, const wchar_t *format, ...) {
    va_list args;
    va_start(args, format);
    int n = md3_vswprintf(buffer, INT_MAX / sizeof(wchar_t), format, args);
    va_end(args);
    return n;
}

int md3_swprintf(wchar_t *buffer, size_t count, const wchar_t *format, ...) {
    va_list args;
    va_start(args, format);
    int n = md3_vswprintf(buffer, count, format, args);
    va_end(args);
    return n;
}

int md3_swscanf(const wchar_t *buffer, const wchar_t *format, ...) {
    std::wstring fixed = posixFormat(format);
    va_list args;
    va_start(args, format);
    int n = vswscanf(buffer, fixed.c_str(), args);
    va_end(args);
    return n;
}

int wsprintfW(LPWSTR buffer, LPCWSTR format, ...) {
    va_list args;
    va_start(args, format);
    int n = md3_vswprintf(buffer, 1024, format, args);
    va_end(args);
    return n;
}

int wsprintfA(LPSTR buffer, LPCSTR format, ...) {
    va_list args;
    va_start(args, format);
    int n = vsnprintf(buffer, 1024, format, args);
    va_end(args);
    return n;
}

HRESULT StringCchPrintfW(LPWSTR dst, size_t count, LPCWSTR format, ...) {
    va_list args;
    va_start(args, format);
    int n = md3_vswprintf(dst, count, format, args);
    va_end(args);
    return n < 0 ? E_FAIL : S_OK;
}

HRESULT StringCchCopyW(LPWSTR dst, size_t count, LPCWSTR src) {
    if (!count)
        return E_INVALIDARG;
    lstrcpynW(dst, src, static_cast<int>(count));
    return wcslen(src) < count ? S_OK : E_FAIL;
}

HRESULT StringCbCopyW(LPWSTR dst, size_t bytes, LPCWSTR src) {
    return StringCchCopyW(dst, bytes / sizeof(wchar_t), src);
}

LPWSTR lstrcpyW(LPWSTR dst, LPCWSTR src) { return wcscpy(dst, src); }
LPSTR lstrcpyA(LPSTR dst, LPCSTR src) { return strcpy(dst, src); }
LPWSTR lstrcatW(LPWSTR dst, LPCWSTR src) { return wcscat(dst, src); }
LPSTR lstrcatA(LPSTR dst, LPCSTR src) { return strcat(dst, src); }
int lstrlenW(LPCWSTR s) { return s ? static_cast<int>(wcslen(s)) : 0; }
int lstrlenA(LPCSTR s) { return s ? static_cast<int>(strlen(s)) : 0; }
int lstrcmpW(LPCWSTR a, LPCWSTR b) { return wcscmp(a, b); }
int lstrcmpA(LPCSTR a, LPCSTR b) { return strcmp(a, b); }
int lstrcmpiW(LPCWSTR a, LPCWSTR b) { return _wcsicmp(a, b); }
int lstrcmpiA(LPCSTR a, LPCSTR b) { return strcasecmp(a, b); }

LPWSTR lstrcpynW(LPWSTR dst, LPCWSTR src, int count) {
    if (count <= 0)
        return dst;
    int i = 0;
    for (; src && i < count - 1 && src[i]; i++)
        dst[i] = src[i];
    dst[i] = 0;
    return dst;
}

LPSTR lstrcpynA(LPSTR dst, LPCSTR src, int count) {
    if (count <= 0)
        return dst;
    int i = 0;
    for (; src && i < count - 1 && src[i]; i++)
        dst[i] = src[i];
    dst[i] = 0;
    return dst;
}

int _wcsnicmp(const wchar_t *a, const wchar_t *b, size_t n) {
    for (size_t i = 0; i < n; i++) {
        wint_t x = towlower(a[i]), y = towlower(b[i]);
        if (x != y)
            return x < y ? -1 : 1;
        if (!x)
            return 0;
    }
    return 0;
}

int _wcsicmp(const wchar_t *a, const wchar_t *b) {
    return _wcsnicmp(a, b, SIZE_MAX);
}

int _wtoi(const wchar_t *s) { return static_cast<int>(wcstol(s, nullptr, 10)); }
double _wtof(const wchar_t *s) { return wcstod(s, nullptr); }

wchar_t *_itow(int value, wchar_t *buffer, int radix) {
    md3_swprintf(buffer, 34, radix == 16 ? L"%x" : L"%d", value);
    return buffer;
}

char *_itoa(int value, char *buffer, int radix) {
    snprintf(buffer, 34, radix == 16 ? "%x" : "%d", value);
    return buffer;
}

LPWSTR CharNextW(LPCWSTR s) {
    return const_cast<LPWSTR>(*s ? s + 1 : s);
}

static void appendUtf8(std::string &out, char32_t c) {
    if (c < 0x80) {
        out += static_cast<char>(c);
    } else if (c < 0x800) {
        out += static_cast<char>(0xC0 | (c >> 6));
        out += static_cast<char>(0x80 | (c & 0x3F));
    } else if (c < 0x10000) {
        out += static_cast<char>(0xE0 | (c >> 12));
        out += static_cast<char>(0x80 | ((c >> 6) & 0x3F));
        out += static_cast<char>(0x80 | (c & 0x3F));
    } else {
        out += static_cast<char>(0xF0 | (c >> 18));
        out += static_cast<char>(0x80 | ((c >> 12) & 0x3F));
        out += static_cast<char>(0x80 | ((c >> 6) & 0x3F));
        out += static_cast<char>(0x80 | (c & 0x3F));
    }
}

static std::wstring decodeUtf8(const char *s, size_t n) {
    std::wstring out;
    for (size_t i = 0; i < n;) {
        unsigned char c = static_cast<unsigned char>(s[i]);
        int extra = c >= 0xF0 ? 3 : c >= 0xE0 ? 2 : c >= 0xC0 ? 1 : 0;
        char32_t cp = extra ? c & (0x3F >> extra) : c;
        bool valid = c < 0x80 || extra;
        for (int k = 1; valid && k <= extra; k++) {
            if (i + k >= n || (static_cast<unsigned char>(s[i + k]) & 0xC0) != 0x80)
                valid = false;
            else
                cp = (cp << 6) | (s[i + k] & 0x3F);
        }
        if (!valid) {
            out += static_cast<wchar_t>(c);
            i++;
        } else {
            out += static_cast<wchar_t>(cp);
            i += extra + 1;
        }
    }
    return out;
}

int MultiByteToWideChar(UINT, DWORD, LPCSTR src, int srclen, LPWSTR dst, int dstlen) {
    size_t n = srclen < 0 ? strlen(src) + 1 : static_cast<size_t>(srclen);
    std::wstring wide = decodeUtf8(src, n);
    if (!dstlen)
        return static_cast<int>(wide.size());
    if (wide.size() > static_cast<size_t>(dstlen))
        return 0;
    wmemcpy(dst, wide.data(), wide.size());
    return static_cast<int>(wide.size());
}

int WideCharToMultiByte(UINT, DWORD, LPCWSTR src, int srclen, LPSTR dst, int dstlen, LPCSTR, LPBOOL useddef) {
    size_t n = srclen < 0 ? wcslen(src) + 1 : static_cast<size_t>(srclen);
    std::string narrow;
    for (size_t i = 0; i < n; i++)
        appendUtf8(narrow, static_cast<char32_t>(src[i]));
    if (useddef)
        *useddef = FALSE;
    if (!dstlen)
        return static_cast<int>(narrow.size());
    if (narrow.size() > static_cast<size_t>(dstlen))
        return 0;
    memcpy(dst, narrow.data(), narrow.size());
    return static_cast<int>(narrow.size());
}

static std::string nativePath(const wchar_t *path) {
    std::string out;
    for (const wchar_t *p = path; *p; p++)
        appendUtf8(out, *p == L'\\' ? L'/' : static_cast<char32_t>(*p));
    return out;
}

static std::string nativePath(const char *path) {
    std::string out(path);
    for (char &c : out)
        if (c == '\\')
            c = '/';
    return out;
}

FILE *_wfopen(const wchar_t *path, const wchar_t *mode) {
    return fopen(nativePath(path).c_str(), nativePath(mode).c_str());
}

static DWORD attributes(const std::string &path) {
    struct stat st;
    if (stat(path.c_str(), &st) != 0)
        return INVALID_FILE_ATTRIBUTES;
    return S_ISDIR(st.st_mode) ? FILE_ATTRIBUTE_DIRECTORY : FILE_ATTRIBUTE_NORMAL;
}

DWORD GetFileAttributesW(LPCWSTR path) { return attributes(nativePath(path)); }
DWORD GetFileAttributesA(LPCSTR path) { return attributes(nativePath(path)); }

struct FindState {
    std::string directory;
    std::vector<std::string> names;
    size_t next = 0;
};

static bool ntfsOrder(const std::string &a, const std::string &b) {
    size_t n = std::min(a.size(), b.size());
    for (size_t i = 0; i < n; i++) {
        int x = toupper(static_cast<unsigned char>(a[i])), y = toupper(static_cast<unsigned char>(b[i]));
        if (x != y)
            return x < y;
    }
    return a.size() < b.size();
}

static bool nextMatch(FindState *state, std::string &name, DWORD &attrs) {
    if (state->next >= state->names.size())
        return false;
    name = state->names[state->next++];
    attrs = attributes(state->directory + "/" + name);
    return true;
}

static FindState *openFind(const std::string &pattern) {
    size_t slash = pattern.rfind('/');
    std::string directory = slash == std::string::npos ? "." : pattern.substr(0, slash);
    std::string mask = slash == std::string::npos ? pattern : pattern.substr(slash + 1);
    if (mask == "*.*")
        mask = "*";
    DIR *dir = opendir(directory.c_str());
    if (!dir)
        return nullptr;
    auto *state = new FindState{directory, {}};
    while (dirent *entry = readdir(dir))
        if (fnmatch(mask.c_str(), entry->d_name, FNM_CASEFOLD) == 0)
            state->names.push_back(entry->d_name);
    closedir(dir);
    std::sort(state->names.begin(), state->names.end(), ntfsOrder);
    return state;
}

static void fillFind(WIN32_FIND_DATAW *data, const std::string &name, DWORD attrs) {
    memset(data, 0, sizeof(*data));
    data->dwFileAttributes = attrs;
    std::wstring wide = decodeUtf8(name.data(), name.size());
    lstrcpynW(data->cFileName, wide.c_str(), MAX_PATH);
}

static void fillFind(WIN32_FIND_DATAA *data, const std::string &name, DWORD attrs) {
    memset(data, 0, sizeof(*data));
    data->dwFileAttributes = attrs;
    lstrcpynA(data->cFileName, name.c_str(), MAX_PATH);
}

template <typename Data>
static HANDLE findFirst(const std::string &pattern, Data *data) {
    FindState *state = openFind(pattern);
    std::string name;
    DWORD attrs;
    if (!state || !nextMatch(state, name, attrs)) {
        delete state;
        return INVALID_HANDLE_VALUE;
    }
    fillFind(data, name, attrs);
    return state;
}

template <typename Data>
static BOOL findNext(HANDLE find, Data *data) {
    std::string name;
    DWORD attrs;
    if (!nextMatch(static_cast<FindState *>(find), name, attrs))
        return FALSE;
    fillFind(data, name, attrs);
    return TRUE;
}

HANDLE FindFirstFileW(LPCWSTR pattern, WIN32_FIND_DATAW *data) { return findFirst(nativePath(pattern), data); }
HANDLE FindFirstFileA(LPCSTR pattern, WIN32_FIND_DATAA *data) { return findFirst(nativePath(pattern), data); }
BOOL FindNextFileW(HANDLE find, WIN32_FIND_DATAW *data) { return findNext(find, data); }
BOOL FindNextFileA(HANDLE find, WIN32_FIND_DATAA *data) { return findNext(find, data); }

BOOL FindClose(HANDLE find) {
    delete static_cast<FindState *>(find);
    return TRUE;
}

BOOL DeleteFileW(LPCWSTR path) { return unlink(nativePath(path).c_str()) == 0; }
BOOL MoveFileW(LPCWSTR from, LPCWSTR to) { return rename(nativePath(from).c_str(), nativePath(to).c_str()) == 0; }
BOOL CopyFileW(LPCWSTR, LPCWSTR, BOOL) { return FALSE; }
BOOL CreateDirectoryW(LPCWSTR path, void *) { return mkdir(nativePath(path).c_str(), 0755) == 0; }

DWORD GetModuleFileNameA(HMODULE, LPSTR path, DWORD size) {
    char buffer[PATH_MAX];
#ifdef __APPLE__
    uint32_t n = sizeof(buffer);
    if (_NSGetExecutablePath(buffer, &n) != 0)
        buffer[0] = 0;
#else
    ssize_t n = readlink("/proc/self/exe", buffer, sizeof(buffer) - 1);
    buffer[n > 0 ? n : 0] = 0;
#endif
    lstrcpynA(path, buffer, static_cast<int>(size));
    return static_cast<DWORD>(strlen(path));
}

DWORD GetModuleFileNameW(HMODULE module, LPWSTR path, DWORD size) {
    char buffer[PATH_MAX];
    GetModuleFileNameA(module, buffer, sizeof(buffer));
    std::wstring wide = decodeUtf8(buffer, strlen(buffer));
    lstrcpynW(path, wide.c_str(), static_cast<int>(size));
    return static_cast<DWORD>(wcslen(path));
}

DWORD GetShortPathNameW(LPCWSTR path, LPWSTR out, DWORD size) {
    lstrcpynW(out, path, static_cast<int>(size));
    return static_cast<DWORD>(wcslen(out));
}

UINT GetPrivateProfileIntW(LPCWSTR, LPCWSTR, INT fallback, LPCWSTR) { return static_cast<UINT>(fallback); }
UINT GetPrivateProfileIntA(LPCSTR, LPCSTR, INT fallback, LPCSTR) { return static_cast<UINT>(fallback); }

DWORD GetPrivateProfileStringW(LPCWSTR, LPCWSTR, LPCWSTR fallback, LPWSTR out, DWORD size, LPCWSTR) {
    if (out != fallback)
        lstrcpynW(out, fallback ? fallback : L"", static_cast<int>(size));
    return static_cast<DWORD>(wcslen(out));
}

DWORD GetPrivateProfileStringA(LPCSTR, LPCSTR, LPCSTR fallback, LPSTR out, DWORD size, LPCSTR) {
    if (out != fallback)
        lstrcpynA(out, fallback ? fallback : "", static_cast<int>(size));
    return static_cast<DWORD>(strlen(out));
}

BOOL WritePrivateProfileStringW(LPCWSTR, LPCWSTR, LPCWSTR, LPCWSTR) { return TRUE; }
BOOL WritePrivateProfileStringA(LPCSTR, LPCSTR, LPCSTR, LPCSTR) { return TRUE; }

int MessageBoxW(HWND, LPCWSTR text, LPCWSTR caption, UINT) {
    fprintf(stderr, "%ls: %ls\n", caption ? caption : L"", text ? text : L"");
    return IDOK;
}

int MessageBoxA(HWND, LPCSTR text, LPCSTR caption, UINT) {
    fprintf(stderr, "%s: %s\n", caption ? caption : "", text ? text : "");
    return IDOK;
}

void OutputDebugStringW(LPCWSTR) {}
void OutputDebugStringA(LPCSTR) {}

void Sleep(DWORD ms) {
    usleep(ms * 1000);
}

DWORD GetTickCount(void) {
    return 0;
}
