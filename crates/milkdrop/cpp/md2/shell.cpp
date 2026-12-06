#ifdef _WIN32
#define COMPILE_MULTIMON_STUBS
#include <windows.h>
#include <multimon.h>
#endif

#include "plugin.h"
#include "vis.h"

Md2SysCallbacks md2_syscb;
HINSTANCE api_localised_hinstance = nullptr;

extern "C" int (*warand)(void) = md3_rand;

winampVisModule mod1 = {};

void getItemData(int) {}

int CPluginShell::InitDesktopMode() { return 0; }
void CPluginShell::CleanUpDesktopMode() {}
int CPluginShell::CreateDesktopIconTexture(IDirect3DTexture9 **) { return 0; }
void CPluginShell::DeselectDesktop() {}
void CPluginShell::UpdateDesktopBitmaps() {}
int CPluginShell::StuffIconBitmaps(int, int, int *) { return 0; }
void CPluginShell::RenderDesktop() {}

INT_PTR CALLBACK CPluginShell::ConfigDialogProc(HWND, UINT, WPARAM, LPARAM) { return FALSE; }
INT_PTR CALLBACK CPluginShell::TabCtrlProc(HWND, UINT, WPARAM, LPARAM) { return FALSE; }
INT_PTR CALLBACK CPluginShell::FontDialogProc(HWND, UINT, WPARAM, LPARAM) { return FALSE; }
INT_PTR CALLBACK CPluginShell::DesktopOptionsDialogProc(HWND, UINT, WPARAM, LPARAM) { return FALSE; }
INT_PTR CALLBACK CPluginShell::DualheadDialogProc(HWND, UINT, WPARAM, LPARAM) { return FALSE; }

#ifndef _WIN32
BOOL PathFileExistsW(LPCWSTR path) {
    return GetFileAttributesW(path) != INVALID_FILE_ATTRIBUTES;
}

void GetDesktopFolder(char *szDesktopFolder) {
    szDesktopFolder[0] = 0;
}

BOOL DoExplorerMenu(HWND, LPCTSTR, POINT) { return FALSE; }
BOOL DoExplorerMenu(HWND, LPITEMIDLIST, POINT) { return FALSE; }

void FindDesktopWindows(HWND *desktop_progman, HWND *desktopview_wnd, HWND *listview_wnd) {
    *desktop_progman = *desktopview_wnd = *listview_wnd = nullptr;
}

void ExecutePidl(LPITEMIDLIST, char *, char *, HWND) {}
#endif
