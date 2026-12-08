#include "runtime.h"
#include "textmgr.h"
#include "wasabi.h"

static unsigned int randState = 1;
static double clockSeconds = 0;

void md3_set_clock(double seconds) {
    clockSeconds = seconds;
}

extern "C" int md3_rand(void) {
    randState = randState * 214013u + 2531011u;
    return (randState >> 16) & 0x7fff;
}

extern "C" void md3_srand(unsigned int seed) {
    randState = seed;
}

extern "C" BOOL md3_query_performance_frequency(LARGE_INTEGER *frequency) {
    frequency->QuadPart = 1000000;
    return TRUE;
}

extern "C" BOOL md3_query_performance_counter(LARGE_INTEGER *count) {
    count->QuadPart = static_cast<LONGLONG>(clockSeconds * 1000000.0);
    return TRUE;
}

extern "C" DWORD md3_time_get_time(void) {
    return static_cast<DWORD>(clockSeconds * 1000.0);
}

struct LangString {
    int id;
    const wchar_t *text;
};

static const LangString langStrings[] = {
#include "strings.inc"
};

static const wchar_t *lookup(int id) {
    for (const LangString &s : langStrings)
        if (s.id == id)
            return s.text;
    return L"";
}

wchar_t *wasabiApiLangString(int id, wchar_t *buffer, int len) {
    if (buffer && len > 0)
        lstrcpynW(buffer, lookup(id), len);
    return buffer;
}

wchar_t *wasabiApiLangString(int id) {
    static wchar_t buffer[4096];
    return wasabiApiLangString(id, buffer, 4096);
}

char *wasabiApiLangStringA(int id, char *buffer, int len) {
    if (buffer && len > 0 && !WideCharToMultiByte(CP_UTF8, 0, lookup(id), -1, buffer, len, nullptr, nullptr))
        buffer[0] = 0;
    return buffer;
}

HMENU wasabiApiLoadMenu(int) {
#ifdef _WIN32
    HMENU menu = CreateMenu();
    AppendMenuW(menu, MF_POPUP, reinterpret_cast<UINT_PTR>(CreatePopupMenu()), L"");
    return menu;
#else
    return reinterpret_cast<HMENU>(1);
#endif
}

HWND wasabiApiCreateDialogParam(int, HWND, DLGPROC, LPARAM) {
    return nullptr;
}

CTextManager::CTextManager() : m_lpDevice(nullptr), m_lpTextSurface(nullptr), m_blit_additively(0), m_next_msg_start_ptr(nullptr), m_b(0) {
    m_nMsg[0] = m_nMsg[1] = 0;
}

CTextManager::~CTextManager() {}

void CTextManager::Init(LPDIRECT3DDEVICE9 device, IDirect3DTexture9 *surface, int additive) {
    m_lpDevice = device;
    m_lpTextSurface = surface;
    m_blit_additively = additive;
}

void CTextManager::Finish() {}

int CTextManager::DrawText(LPD3DXFONT, char *, RECT *, DWORD, DWORD, bool, DWORD) {
    return 0;
}

int CTextManager::DrawTextW(LPD3DXFONT, wchar_t *, RECT *, DWORD, DWORD, bool, DWORD) {
    return 0;
}

void CTextManager::DrawBox(LPRECT, DWORD) {}

void CTextManager::DrawNow() {}

void CTextManager::ClearAll() {}
