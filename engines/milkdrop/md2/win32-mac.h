#pragma once

#include <windows.h>

typedef WORD ATOM;
typedef HANDLE HKEY;

typedef struct {
    HWND hwndFrom;
    UINT_PTR idFrom;
    UINT code;
} NMHDR;

typedef struct {
    UINT cbSize;
    int iContextType;
    int iCtrlId;
    HANDLE hItemHandle;
    DWORD_PTR dwContextId;
    POINT MousePos;
} HELPINFO;

typedef struct {
    ULONG_PTR dwData;
    DWORD cbData;
    void *lpData;
} COPYDATASTRUCT, *PCOPYDATASTRUCT;

typedef struct {
    HWND hwnd;
    HWND hwndInsertAfter;
    int x, y, cx, cy;
    UINT flags;
} WINDOWPOS, *LPWINDOWPOS;

typedef TEXTMETRICA TEXTMETRIC;
typedef LOGFONTW LOGFONT;

typedef struct {
    USHORT cb;
    BYTE abID[1];
} SHITEMID;

typedef struct {
    SHITEMID mkid;
} ITEMIDLIST, *LPITEMIDLIST;

#define MAKELPARAM(l, h) ((LPARAM)(DWORD)MAKELONG(l, h))

#define WM_LBUTTONDOWN 0x0201
#define WM_LBUTTONUP 0x0202
#define WM_LBUTTONDBLCLK 0x0203
#define WM_RBUTTONDOWN 0x0204
#define WM_RBUTTONUP 0x0205
#define WM_MOUSEMOVE 0x0200
#define WM_CONTEXTMENU 0x007B
#define WM_INITDIALOG 0x0110
#define WM_HELP 0x0053
#define WM_SYSCOMMAND 0x0112
#define WM_SETCURSOR 0x0020
#define WM_NCHITTEST 0x0084
#define WM_NCACTIVATE 0x0086
#define WM_COPYDATA 0x004A

#define TBM_GETPOS (WM_USER + 0)
#define TBM_SETTIC (WM_USER + 4)
#define TBM_SETPOS (WM_USER + 5)
#define TBM_SETRANGEMIN (WM_USER + 7)
#define TBM_SETRANGEMAX (WM_USER + 8)
#define LVM_GETTEXTCOLOR 0x1023
#define LVM_SETITEMPOSITION 0x100F

#define MK_CONTROL 0x0008
#define MF_BYCOMMAND 0x0
#define MF_UNCHECKED 0x0
#define MF_CHECKED 0x8
#define TPM_VERTICAL 0x0040
#define SWP_NOOWNERZORDER 0x0200
#define SC_SIZE 0xF000
#define SC_MOVE 0xF010
#define SC_MAXIMIZE 0xF030
#define SC_KEYMENU 0xF100
#define SC_MONITORPOWER 0xF170
#define HWND_BOTTOM ((HWND)1)
#define HTCLIENT 1
#define GW_HWNDLAST 1
#define GW_HWNDPREV 3
#define COLOR_BACKGROUND 1
#define COLOR_HIGHLIGHT 13
#define COLOR_HIGHLIGHTTEXT 14
#define KEYEVENTF_EXTENDEDKEY 0x0001
#define KEYEVENTF_KEYUP 0x0002

inline BOOL SetWindowText(HWND, LPCSTR) { return FALSE; }
inline int GetWindowText(HWND, LPSTR buffer, int size) {
    if (buffer && size > 0)
        buffer[0] = 0;
    return 0;
}
inline BOOL CheckDlgButton(HWND, int, UINT) { return FALSE; }
inline DWORD GetSysColor(int) { return 0; }
inline BOOL SetForegroundWindow(HWND) { return FALSE; }
inline HWND SetActiveWindow(HWND) { return nullptr; }
inline BOOL IsWindowVisible(HWND) { return FALSE; }
inline HWND GetWindow(HWND, UINT) { return nullptr; }
inline BOOL GetCursorPos(POINT *p) {
    p->x = p->y = 0;
    return FALSE;
}
inline HANDLE SetCursor(HANDLE) { return nullptr; }
inline BOOL IntersectRect(RECT *out, const RECT *a, const RECT *b) {
    out->left = a->left > b->left ? a->left : b->left;
    out->top = a->top > b->top ? a->top : b->top;
    out->right = a->right < b->right ? a->right : b->right;
    out->bottom = a->bottom < b->bottom ? a->bottom : b->bottom;
    if (out->left >= out->right || out->top >= out->bottom) {
        out->left = out->top = out->right = out->bottom = 0;
        return FALSE;
    }
    return TRUE;
}
inline HMENU GetSubMenu(HMENU menu, int) { return menu; }
inline DWORD CheckMenuItem(HMENU, UINT, UINT) { return 0; }
inline void keybd_event(BYTE, BYTE, DWORD, ULONG_PTR) {}
inline HINSTANCE ShellExecuteW(HWND, LPCWSTR, LPCWSTR, LPCWSTR, LPCWSTR, INT) { return (HINSTANCE)0; }
BOOL PathFileExistsW(LPCWSTR path);
inline HMODULE LoadLibrary(LPCSTR) { return nullptr; }
inline void *GetProcAddress(HMODULE, LPCSTR) { return nullptr; }

void GetDesktopFolder(char *szDesktopFolder);
BOOL DoExplorerMenu(HWND hwnd, LPCTSTR pszPath, POINT point);
BOOL DoExplorerMenu(HWND hwnd, LPITEMIDLIST pidl, POINT point);
void FindDesktopWindows(HWND *desktop_progman, HWND *desktopview_wnd, HWND *listview_wnd);
void ExecutePidl(LPITEMIDLIST pidl, char *szPathAndFile, char *szWorkingDirectory, HWND hWnd);
