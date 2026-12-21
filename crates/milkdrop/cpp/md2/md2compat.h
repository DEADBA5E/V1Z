#pragma once

#include "md3compat.h"

#if defined(__cplusplus) && !defined(_WIN32)
#include "win32-posix.h"
#endif

#define NULLSOFT_APIH

#ifdef __cplusplus
#include "wasabi.h"

struct SysCallback {
    enum { BROWSER = 0 };
};

struct BrowserCallback {
    enum { ONOPENURL = 0 };
};

struct Md2SysCallbacks {
    void syscb_issueCallback(int, int, intptr_t, intptr_t) {}
};

extern Md2SysCallbacks md2_syscb;
extern HINSTANCE api_localised_hinstance;
extern HINSTANCE api_orig_hinstance;

#define WASABI_API_SYSCB (&md2_syscb)
#define WASABI_API_LNG_HINST api_localised_hinstance
#define WASABI_API_ORIG_HINST api_orig_hinstance
#define WASABI_API_LNGSTRINGW(id) wasabiApiLangString(id)
#define WASABI_API_LNGSTRINGW_BUF(id, buf, len) wasabiApiLangString(id, buf, len)
#define WASABI_API_LNGSTRING_BUF(id, buf, len) wasabiApiLangStringA(id, buf, len)
#define WASABI_API_LOADMENU(id) wasabiApiLoadMenu(id)
#define WASABI_API_CREATEDIALOGPARAMW(id, parent, proc, param) wasabiApiCreateDialogParam(id, parent, (DLGPROC)(proc), param)
#define WASABI_API_DIALOGBOXPARAMW(id, parent, proc, param) ((INT_PTR)0)
#endif
