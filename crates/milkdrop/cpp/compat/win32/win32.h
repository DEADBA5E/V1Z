#pragma once

#include <cstdarg>
#include <cstdint>
#include <cstdio>
#include <cstring>
#include <cwchar>

typedef double DOUBLE;
typedef char TCHAR;
typedef const char *LPCTSTR;
typedef char *LPTSTR;
typedef BYTE *LPBYTE;
typedef BYTE *PBYTE;
typedef GUID *LPGUID;
#define __int64 long long
typedef void *_locale_t;
typedef LONG_PTR LRESULT;
typedef UINT_PTR WPARAM;
typedef LONG_PTR LPARAM;
typedef HANDLE HMENU;
typedef HANDLE HFONT;
typedef HANDLE HBRUSH;
typedef HANDLE HBITMAP;
typedef HANDLE HGDIOBJ;
typedef HANDLE HICON;
typedef HANDLE HCURSOR;
typedef HANDLE HGLOBAL;
typedef HANDLE HRSRC;
typedef HANDLE HPALETTE;
typedef int *LPINT;
typedef unsigned short *LPWORD;
typedef BOOL *LPBOOL;
typedef DWORD LCID;
typedef struct IStream IStream;

#define CALLBACK
#define DECLARE_INTERFACE_IID_(iface, base, iid) struct iface : public base
#define APIENTRY
#define WINBASEAPI
#define STDAPI extern "C" HRESULT
#define STDAPI_(type) extern "C" type
#define __cdecl
#define __forceinline inline __attribute__((always_inline))
#define UNREFERENCED_PARAMETER(x) (void)(x)

typedef LRESULT (*WNDPROC)(HWND, UINT, WPARAM, LPARAM);
typedef INT_PTR (*DLGPROC)(HWND, UINT, WPARAM, LPARAM);

#define MAX_PATH 260
#define _MAX_PATH MAX_PATH
#define LF_FACESIZE 32
#define INFINITE 0xFFFFFFFF
#define NOERROR 0
#define ERROR_SUCCESS 0L
#define ERROR_CLASS_ALREADY_EXISTS 1410L
#define EXCEPTION_EXECUTE_HANDLER 1
#define INVALID_FILE_ATTRIBUTES ((DWORD)-1)
#define FILE_ATTRIBUTE_READONLY 0x01
#define FILE_ATTRIBUTE_HIDDEN 0x02
#define FILE_ATTRIBUTE_DIRECTORY 0x10
#define FILE_ATTRIBUTE_NORMAL 0x80

#define LOWORD(l) ((WORD)(((DWORD_PTR)(l)) & 0xffff))
#define HIWORD(l) ((WORD)((((DWORD_PTR)(l)) >> 16) & 0xffff))
#define LOBYTE(w) ((BYTE)(((DWORD_PTR)(w)) & 0xff))
#define MAKELONG(a, b) ((LONG)(((WORD)(a)) | ((DWORD)((WORD)(b))) << 16))
#define MAKEINTRESOURCE(i) ((LPSTR)((ULONG_PTR)((WORD)(i))))
#define MAKEINTRESOURCEW(i) ((LPWSTR)((ULONG_PTR)((WORD)(i))))
#define CopyMemory(d, s, n) memcpy((d), (s), (n))
#define MoveMemory(d, s, n) memmove((d), (s), (n))
#define FillMemory(d, n, v) memset((d), (v), (n))
typedef ULONG_PTR DWORD_PTR;

#define CP_ACP 0
#define CP_UTF8 65001
#define WC_NO_BEST_FIT_CHARS 0x400

#define MB_OK 0x0
#define MB_YESNO 0x4
#define MB_ICONERROR 0x10
#define MB_ICONWARNING 0x30
#define MB_TASKMODAL 0x2000
#define MB_SETFOREGROUND 0x10000
#define MB_TOPMOST 0x40000
#define IDOK 1
#define IDCANCEL 2
#define IDYES 6
#define IDNO 7

#define DT_TOP 0x0
#define DT_LEFT 0x0
#define DT_CENTER 0x1
#define DT_RIGHT 0x2
#define DT_VCENTER 0x4
#define DT_BOTTOM 0x8
#define DT_WORDBREAK 0x10
#define DT_SINGLELINE 0x20
#define DT_EXPANDTABS 0x40
#define DT_NOCLIP 0x100
#define DT_CALCRECT 0x400
#define DT_NOPREFIX 0x800
#define DT_END_ELLIPSIS 0x8000
#define DT_WORD_ELLIPSIS 0x40000

#define DEFAULT_CHARSET 1
#define OUT_DEFAULT_PRECIS 0
#define CLIP_DEFAULT_PRECIS 0
#define DEFAULT_QUALITY 0
#define ANTIALIASED_QUALITY 4
#define DEFAULT_PITCH 0
#define FW_NORMAL 400
#define FW_BOLD 700

#define WM_USER 0x0400
#define WM_CREATE 0x0001
#define WM_DESTROY 0x0002
#define WM_SIZE 0x0005
#define WM_SETFOCUS 0x0007
#define WM_KILLFOCUS 0x0008
#define WM_CLOSE 0x0010
#define WM_ERASEBKGND 0x0014
#define WM_GETMINMAXINFO 0x0024
#define WM_WINDOWPOSCHANGING 0x0046
#define WM_KEYDOWN 0x0100
#define WM_KEYUP 0x0101
#define WM_CHAR 0x0102
#define WM_SYSKEYDOWN 0x0104
#define WM_SYSKEYUP 0x0105
#define WM_SYSCHAR 0x0106
#define WM_COMMAND 0x0111
#define WM_ENTERSIZEMOVE 0x0231
#define WM_EXITSIZEMOVE 0x0232

#define VK_BACK 0x08
#define VK_TAB 0x09
#define VK_RETURN 0x0D
#define VK_SHIFT 0x10
#define VK_CONTROL 0x11
#define VK_MENU 0x12
#define VK_ESCAPE 0x1B
#define VK_SPACE 0x20
#define VK_PRIOR 0x21
#define VK_NEXT 0x22
#define VK_END 0x23
#define VK_HOME 0x24
#define VK_LEFT 0x25
#define VK_UP 0x26
#define VK_RIGHT 0x27
#define VK_DOWN 0x28
#define VK_INSERT 0x2D
#define VK_DELETE 0x2E
#define VK_F1 0x70
#define VK_F2 0x71
#define VK_F3 0x72
#define VK_F4 0x73
#define VK_F5 0x74
#define VK_F6 0x75
#define VK_F7 0x76
#define VK_F8 0x77
#define VK_F9 0x78
#define VK_F10 0x79
#define VK_F11 0x7A
#define VK_F12 0x7B
#define VK_SCROLL 0x91

#define CB_ERR (-1)
#define CB_ADDSTRING 0x0143
#define CB_GETCOUNT 0x0146
#define CB_GETCURSEL 0x0147
#define CB_SETCURSEL 0x014E
#define CB_GETITEMDATA 0x0150
#define CB_SETITEMDATA 0x0151
#define BM_GETCHECK 0x00F0
#define BST_CHECKED 1
#define CF_TEXT 1
#define CF_UNICODETEXT 13
#define GMEM_MOVEABLE 0x2
#define GMEM_DDESHARE 0x2000

#define SW_HIDE 0
#define SW_SHOWNORMAL 1
#define SW_SHOWMINIMIZED 2
#define SW_SHOW 5
#define SWP_NOSIZE 0x1
#define SWP_NOMOVE 0x2
#define SWP_NOZORDER 0x4
#define SWP_NOACTIVATE 0x10
#define SWP_DRAWFRAME 0x20
#define SWP_FRAMECHANGED 0x20
#define SIZE_RESTORED 0
#define SIZE_MINIMIZED 1
#define SIZE_MAXIMIZED 2
#define SIZE_MAXHIDE 4
#define WS_OVERLAPPED 0x0
#define WS_POPUP 0x80000000L
#define WS_VISIBLE 0x10000000L
#define WS_CAPTION 0xC00000L
#define WS_SYSMENU 0x80000L
#define WS_THICKFRAME 0x40000L
#define WS_MINIMIZEBOX 0x20000L
#define WS_MAXIMIZEBOX 0x10000L
#define WS_OVERLAPPEDWINDOW (WS_OVERLAPPED | WS_CAPTION | WS_SYSMENU | WS_THICKFRAME | WS_MINIMIZEBOX | WS_MAXIMIZEBOX)
#define WS_EX_APPWINDOW 0x40000L
#define WS_EX_TOPMOST 0x8L
#define CS_VREDRAW 0x1
#define CS_HREDRAW 0x2
#define CS_DBLCLKS 0x8
#define GWL_STYLE (-16)
#define GWL_EXSTYLE (-20)
#define GWL_WNDPROC (-4)
#define GWLP_WNDPROC (-4)
#define GWLP_USERDATA (-21)
#define HWND_TOPMOST ((HWND)-1)
#define HWND_NOTOPMOST ((HWND)-2)
#define IDC_ARROW MAKEINTRESOURCE(32512)
#define TPM_LEFTALIGN 0x0
#define TPM_LEFTBUTTON 0x0
#define TPM_RIGHTBUTTON 0x2
#define TPM_RETURNCMD 0x100
#define THREAD_PRIORITY_NORMAL 0
#define THREAD_PRIORITY_ABOVE_NORMAL 1
#define THREAD_PRIORITY_HIGHEST 2
#define KEY_READ 0x20019
#define REG_SZ 1
#define HKEY_CURRENT_USER ((HKEY)(ULONG_PTR)0x80000001)
#define SE_ERR_FNF 2
#define SE_ERR_PNF 3
#define SE_ERR_ACCESSDENIED 5
#define SE_ERR_SHARE 26
#define SE_ERR_NOASSOC 31
#define SEE_MASK_IDLIST 0x4
#define SEE_MASK_INVOKEIDLIST 0xC
#define SEE_MASK_FLAG_NO_UI 0x400
#define BLACK_BRUSH 4

typedef struct {
    LONG tmHeight, tmAscent, tmDescent, tmInternalLeading, tmExternalLeading, tmAveCharWidth, tmMaxCharWidth, tmWeight, tmOverhang, tmDigitizedAspectX, tmDigitizedAspectY;
    char tmFirstChar, tmLastChar, tmDefaultChar, tmBreakChar;
    BYTE tmItalic, tmUnderlined, tmStruckOut, tmPitchAndFamily, tmCharSet;
} TEXTMETRICA;

typedef struct {
    LONG tmHeight, tmAscent, tmDescent, tmInternalLeading, tmExternalLeading, tmAveCharWidth, tmMaxCharWidth, tmWeight, tmOverhang, tmDigitizedAspectX, tmDigitizedAspectY;
    WCHAR tmFirstChar, tmLastChar, tmDefaultChar, tmBreakChar;
    BYTE tmItalic, tmUnderlined, tmStruckOut, tmPitchAndFamily, tmCharSet;
} TEXTMETRICW;

typedef struct {
    FLOAT gmfBlackBoxX, gmfBlackBoxY;
    struct { FLOAT x, y; } gmfptGlyphOrigin;
    FLOAT gmfCellIncX, gmfCellIncY;
} GLYPHMETRICSFLOAT, *LPGLYPHMETRICSFLOAT;

typedef struct {
    DWORD dwFileAttributes;
    DWORD nFileSizeHigh, nFileSizeLow;
    WCHAR cFileName[MAX_PATH];
    WCHAR cAlternateFileName[14];
} WIN32_FIND_DATAW, *LPWIN32_FIND_DATAW;

typedef struct {
    DWORD dwFileAttributes;
    DWORD nFileSizeHigh, nFileSizeLow;
    CHAR cFileName[MAX_PATH];
    CHAR cAlternateFileName[14];
} WIN32_FIND_DATAA, *LPWIN32_FIND_DATAA;
typedef WIN32_FIND_DATAA WIN32_FIND_DATA;

typedef struct {
    WORD dmSize, dmDriverExtra;
    DWORD dmFields, dmBitsPerPel, dmPelsWidth, dmPelsHeight, dmDisplayFrequency;
} DEVMODE, DEVMODEW;

typedef struct {
    DWORD cbSize;
    RECT rcMonitor, rcWork;
    DWORD dwFlags;
} MONITORINFO;

typedef struct {
    UINT length, flags, showCmd;
    POINT ptMinPosition, ptMaxPosition;
    RECT rcNormalPosition;
} WINDOWPLACEMENT;

typedef struct {
    POINT ptReserved, ptMaxSize, ptMaxPosition, ptMinTrackSize, ptMaxTrackSize;
} MINMAXINFO;

typedef struct {
    UINT style;
    WNDPROC lpfnWndProc;
    int cbClsExtra, cbWndExtra;
    HINSTANCE hInstance;
    HICON hIcon;
    HCURSOR hCursor;
    HBRUSH hbrBackground;
    LPCWSTR lpszMenuName, lpszClassName;
} WNDCLASSW;

typedef struct {
    UINT style;
    WNDPROC lpfnWndProc;
    int cbClsExtra, cbWndExtra;
    HINSTANCE hInstance;
    HICON hIcon;
    HCURSOR hCursor;
    HBRUSH hbrBackground;
    LPCSTR lpszMenuName, lpszClassName;
} WNDCLASS;

typedef struct {
    LONG lfHeight, lfWidth, lfEscapement, lfOrientation, lfWeight;
    BYTE lfItalic, lfUnderline, lfStrikeOut, lfCharSet, lfOutPrecision, lfClipPrecision, lfQuality, lfPitchAndFamily;
    WCHAR lfFaceName[LF_FACESIZE];
} LOGFONTW;

typedef struct {
    HWND hwnd;
    UINT message;
    WPARAM wParam;
    LPARAM lParam;
    DWORD time;
    POINT pt;
} MSG;

typedef struct {
    void *lpCreateParams;
    HINSTANCE hInstance;
    HMENU hMenu;
    HWND hwndParent;
    int cy, cx, y, x;
    LONG style;
    LPCSTR lpszName, lpszClass;
    DWORD dwExStyle;
} CREATESTRUCT;

typedef struct {
    LONG LockCount;
} CRITICAL_SECTION, *LPCRITICAL_SECTION;

inline void InitializeCriticalSection(CRITICAL_SECTION *cs) { cs->LockCount = 0; }
inline void DeleteCriticalSection(CRITICAL_SECTION *) {}
inline void EnterCriticalSection(CRITICAL_SECTION *cs) { cs->LockCount++; }
inline void LeaveCriticalSection(CRITICAL_SECTION *cs) { cs->LockCount--; }

int md3_swprintf(wchar_t *buffer, const wchar_t *format, ...);
int md3_swprintf(wchar_t *buffer, size_t count, const wchar_t *format, ...);
int md3_vswprintf(wchar_t *buffer, size_t count, const wchar_t *format, va_list args);
int md3_swscanf(const wchar_t *buffer, const wchar_t *format, ...);
#define swprintf md3_swprintf
#define vswprintf md3_vswprintf
#define swscanf md3_swscanf
int wsprintfW(LPWSTR buffer, LPCWSTR format, ...);
int wsprintfA(LPSTR buffer, LPCSTR format, ...);
#define wsprintf wsprintfA

LPWSTR lstrcpyW(LPWSTR dst, LPCWSTR src);
LPSTR lstrcpyA(LPSTR dst, LPCSTR src);
LPWSTR lstrcpynW(LPWSTR dst, LPCWSTR src, int count);
LPSTR lstrcpynA(LPSTR dst, LPCSTR src, int count);
LPWSTR lstrcatW(LPWSTR dst, LPCWSTR src);
LPSTR lstrcatA(LPSTR dst, LPCSTR src);
int lstrlenW(LPCWSTR s);
int lstrlenA(LPCSTR s);
int lstrcmpW(LPCWSTR a, LPCWSTR b);
int lstrcmpA(LPCSTR a, LPCSTR b);
int lstrcmpiW(LPCWSTR a, LPCWSTR b);
int lstrcmpiA(LPCSTR a, LPCSTR b);
#define lstrcpy lstrcpyA
#define lstrcpyn lstrcpynA
#define lstrcat lstrcatA
#define lstrlen lstrlenA
#define lstrcmp lstrcmpA
#define lstrcmpi lstrcmpiA

int _wcsicmp(const wchar_t *a, const wchar_t *b);
int _wcsnicmp(const wchar_t *a, const wchar_t *b, size_t n);
#define wcsicmp _wcsicmp
#define wcsnicmp _wcsnicmp
#define _stricmp strcasecmp
#define _strnicmp strncasecmp
#define stricmp strcasecmp
#define strnicmp strncasecmp
int _wtoi(const wchar_t *s);
double _wtof(const wchar_t *s);
wchar_t *_itow(int value, wchar_t *buffer, int radix);
char *_itoa(int value, char *buffer, int radix);
#define _sscanf_l(buffer, format, locale, ...) sscanf(buffer, format, __VA_ARGS__)
#define _atoi_l(s, locale) atoi(s)
#define _snprintf snprintf
#define _vsnprintf vsnprintf
#define _strdup strdup
#define _wcsdup wcsdup
LPWSTR CharNextW(LPCWSTR s);
inline BOOL PathIsURLW(LPCWSTR path) { return wcsstr(path, L"://") != nullptr; }

HRESULT StringCchPrintfW(LPWSTR dst, size_t count, LPCWSTR format, ...);
HRESULT StringCbCopyW(LPWSTR dst, size_t bytes, LPCWSTR src);
HRESULT StringCchCopyW(LPWSTR dst, size_t count, LPCWSTR src);

int MultiByteToWideChar(UINT codepage, DWORD flags, LPCSTR src, int srclen, LPWSTR dst, int dstlen);
int WideCharToMultiByte(UINT codepage, DWORD flags, LPCWSTR src, int srclen, LPSTR dst, int dstlen, LPCSTR defchar, LPBOOL useddef);

FILE *_wfopen(const wchar_t *path, const wchar_t *mode);
DWORD GetFileAttributesW(LPCWSTR path);
DWORD GetFileAttributesA(LPCSTR path);
HANDLE FindFirstFileW(LPCWSTR pattern, WIN32_FIND_DATAW *data);
BOOL FindNextFileW(HANDLE find, WIN32_FIND_DATAW *data);
HANDLE FindFirstFileA(LPCSTR pattern, WIN32_FIND_DATAA *data);
BOOL FindNextFileA(HANDLE find, WIN32_FIND_DATAA *data);
BOOL FindClose(HANDLE find);
BOOL DeleteFileW(LPCWSTR path);
BOOL MoveFileW(LPCWSTR from, LPCWSTR to);
BOOL CopyFileW(LPCWSTR from, LPCWSTR to, BOOL failIfExists);
BOOL CreateDirectoryW(LPCWSTR path, void *security);
DWORD GetModuleFileNameW(HMODULE module, LPWSTR path, DWORD size);
DWORD GetModuleFileNameA(HMODULE module, LPSTR path, DWORD size);
DWORD GetShortPathNameW(LPCWSTR path, LPWSTR out, DWORD size);

UINT GetPrivateProfileIntW(LPCWSTR section, LPCWSTR key, INT fallback, LPCWSTR file);
UINT GetPrivateProfileIntA(LPCSTR section, LPCSTR key, INT fallback, LPCSTR file);
DWORD GetPrivateProfileStringW(LPCWSTR section, LPCWSTR key, LPCWSTR fallback, LPWSTR out, DWORD size, LPCWSTR file);
DWORD GetPrivateProfileStringA(LPCSTR section, LPCSTR key, LPCSTR fallback, LPSTR out, DWORD size, LPCSTR file);
BOOL WritePrivateProfileStringW(LPCWSTR section, LPCWSTR key, LPCWSTR value, LPCWSTR file);
BOOL WritePrivateProfileStringA(LPCSTR section, LPCSTR key, LPCSTR value, LPCSTR file);
#define GetPrivateProfileInt GetPrivateProfileIntA
#define GetPrivateProfileString GetPrivateProfileStringA
#define WritePrivateProfileString WritePrivateProfileStringA

int MessageBoxW(HWND window, LPCWSTR text, LPCWSTR caption, UINT type);
int MessageBoxA(HWND window, LPCSTR text, LPCSTR caption, UINT type);
#define MessageBox MessageBoxA
void OutputDebugStringW(LPCWSTR text);
void OutputDebugStringA(LPCSTR text);
#define OutputDebugString OutputDebugStringA
#define DrawText DrawTextA
void Sleep(DWORD ms);
DWORD GetTickCount(void);
inline DWORD GetLastError(void) { return 0; }
inline void SetLastError(DWORD) {}
inline UINT timeBeginPeriod(UINT) { return 0; }
inline UINT timeEndPeriod(UINT) { return 0; }

typedef unsigned (*md3_thread_proc)(void *);
inline uintptr_t _beginthreadex(void *, unsigned, md3_thread_proc, void *, unsigned, unsigned *) { return 0; }
inline void _endthreadex(unsigned) {}
inline HANDLE CreateThread(void *, SIZE_T, DWORD (*)(void *), void *, DWORD, DWORD *) { return nullptr; }
inline BOOL CloseHandle(HANDLE) { return TRUE; }
inline BOOL TerminateThread(HANDLE, DWORD) { return TRUE; }
inline BOOL SetThreadPriority(HANDLE, int) { return TRUE; }
inline HANDLE GetCurrentThread(void) { return nullptr; }
inline DWORD WaitForSingleObject(HANDLE, DWORD) { return WAIT_OBJECT_0; }

inline BOOL SetRect(RECT *r, int left, int top, int right, int bottom) {
    r->left = left;
    r->top = top;
    r->right = right;
    r->bottom = bottom;
    return TRUE;
}
inline BOOL IsRectEmpty(const RECT *r) { return r->right <= r->left || r->bottom <= r->top; }

inline SHORT GetKeyState(int) { return 0; }
inline SHORT GetAsyncKeyState(int) { return 0; }
inline HWND GetFocus(void) { return nullptr; }
inline HWND SetFocus(HWND) { return nullptr; }
inline HWND GetParent(HWND) { return nullptr; }
inline HWND GetDesktopWindow(void) { return nullptr; }
inline HWND FindWindowW(LPCWSTR, LPCWSTR) { return nullptr; }
inline HWND FindWindowA(LPCSTR, LPCSTR) { return nullptr; }
inline HWND FindWindowExW(HWND, HWND, LPCWSTR, LPCWSTR) { return nullptr; }
inline HWND FindWindowExA(HWND, HWND, LPCSTR, LPCSTR) { return nullptr; }
#define FindWindow FindWindowA
#define FindWindowEx FindWindowExA
inline HWND GetDlgItem(HWND, int) { return nullptr; }
inline BOOL GetClientRect(HWND, RECT *r) { return SetRect(r, 0, 0, 0, 0); }
inline BOOL GetWindowRect(HWND, RECT *r) { return SetRect(r, 0, 0, 0, 0); }
inline BOOL ClientToScreen(HWND, POINT *) { return FALSE; }
inline BOOL ScreenToClient(HWND, POINT *) { return FALSE; }
inline BOOL GetWindowPlacement(HWND, WINDOWPLACEMENT *wp) { wp->showCmd = SW_SHOWNORMAL; return TRUE; }
inline BOOL SetWindowPos(HWND, HWND, int, int, int, int, UINT) { return TRUE; }
inline BOOL AdjustWindowRect(RECT *, DWORD, BOOL) { return TRUE; }
inline BOOL ShowWindow(HWND, int) { return TRUE; }
inline BOOL DestroyWindow(HWND) { return TRUE; }
inline BOOL InvalidateRect(HWND, const RECT *, BOOL) { return TRUE; }
inline BOOL SetWindowTextW(HWND, LPCWSTR) { return TRUE; }
inline int GetWindowTextW(HWND, LPWSTR s, int) { if (s) *s = 0; return 0; }
inline LONG_PTR SetWindowLongPtr(HWND, int, LONG_PTR) { return 0; }
inline LONG_PTR GetWindowLongPtr(HWND, int) { return 0; }
inline LONG SetWindowLongW(HWND, int, LONG) { return 0; }
inline LONG GetWindowLongW(HWND, int) { return 0; }
inline LONG GetWindowLong(HWND, int) { return 0; }
#define SetWindowLongPtrW SetWindowLongPtr
#define GetWindowLongPtrW GetWindowLongPtr
inline HWND CreateWindowExW(DWORD, LPCWSTR, LPCWSTR, DWORD, int, int, int, int, HWND, HMENU, HINSTANCE, void *) { return nullptr; }
inline HWND CreateWindowEx(DWORD, LPCSTR, LPCSTR, DWORD, int, int, int, int, HWND, HMENU, HINSTANCE, void *) { return nullptr; }
inline WORD RegisterClassW(const WNDCLASSW *) { return 0; }
inline WORD RegisterClass(const WNDCLASS *) { return 0; }
inline BOOL UnregisterClassW(LPCWSTR, HINSTANCE) { return TRUE; }
inline BOOL UnregisterClass(LPCSTR, HINSTANCE) { return TRUE; }
inline LRESULT DefWindowProcW(HWND, UINT, WPARAM, LPARAM) { return 0; }
inline LRESULT DefWindowProc(HWND, UINT, WPARAM, LPARAM) { return 0; }
inline LRESULT CallWindowProc(WNDPROC, HWND, UINT, WPARAM, LPARAM) { return 0; }
inline LRESULT SendMessageW(HWND, UINT, WPARAM, LPARAM) { return 0; }
inline LRESULT SendMessage(HWND, UINT, WPARAM, LPARAM) { return 0; }
inline LRESULT SendDlgItemMessage(HWND, int, UINT, WPARAM, LPARAM) { return 0; }
inline BOOL PostMessage(HWND, UINT, WPARAM, LPARAM) { return TRUE; }
inline BOOL PostMessageW(HWND, UINT, WPARAM, LPARAM) { return TRUE; }
inline void PostQuitMessage(int) {}
inline HCURSOR LoadCursor(HINSTANCE, LPCSTR) { return nullptr; }
inline HICON LoadIcon(HINSTANCE, LPCSTR) { return nullptr; }
inline int ShowCursor(BOOL) { return 0; }
inline HMENU CreatePopupMenu(void) { return nullptr; }
inline BOOL DestroyMenu(HMENU) { return TRUE; }
inline BOOL TrackPopupMenuEx(HMENU, UINT, int, int, HWND, void *) { return FALSE; }
inline BOOL EnumDisplaySettings(LPCSTR, DWORD, DEVMODE *) { return FALSE; }
inline BOOL EnumDisplaySettingsW(LPCWSTR, DWORD, DEVMODE *) { return FALSE; }
inline BOOL GetMonitorInfo(HMONITOR, MONITORINFO *) { return FALSE; }
inline BOOL GetMonitorInfoW(HMONITOR, MONITORINFO *) { return FALSE; }
inline int GetSystemMetrics(int) { return 0; }
inline BOOL SystemParametersInfo(UINT, UINT, void *, UINT) { return FALSE; }

inline BOOL OpenClipboard(HWND) { return FALSE; }
inline BOOL CloseClipboard(void) { return TRUE; }
inline BOOL EmptyClipboard(void) { return TRUE; }
inline HANDLE GetClipboardData(UINT) { return nullptr; }
inline HANDLE SetClipboardData(UINT, HANDLE) { return nullptr; }
inline HGLOBAL GlobalAlloc(UINT, SIZE_T) { return nullptr; }
inline void *GlobalLock(HGLOBAL) { return nullptr; }
inline BOOL GlobalUnlock(HGLOBAL) { return TRUE; }
inline HGLOBAL GlobalFree(HGLOBAL) { return nullptr; }

inline HFONT CreateFontW(int, int, int, int, int, DWORD, DWORD, DWORD, DWORD, DWORD, DWORD, DWORD, DWORD, LPCWSTR) { return (HFONT)1; }
inline BOOL DeleteObject(HGDIOBJ) { return TRUE; }
inline HGDIOBJ SelectObject(HDC, HGDIOBJ) { return nullptr; }
inline HGDIOBJ GetStockObject(int) { return nullptr; }
inline HBRUSH CreateSolidBrush(COLORREF) { return nullptr; }
inline HDC GetDC(HWND) { return nullptr; }
inline int ReleaseDC(HWND, HDC) { return 1; }

inline HRSRC FindResource(HMODULE, LPCSTR, LPCSTR) { return nullptr; }
inline HGLOBAL LoadResource(HMODULE, HRSRC) { return nullptr; }
inline void *LockResource(HGLOBAL) { return nullptr; }
