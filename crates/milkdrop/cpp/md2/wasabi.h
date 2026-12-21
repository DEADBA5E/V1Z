#pragma once

#include <windows.h>

wchar_t *wasabiApiLangString(int id, wchar_t *buffer, int len);
wchar_t *wasabiApiLangString(int id);
char *wasabiApiLangStringA(int id, char *buffer, int len);
HMENU wasabiApiLoadMenu(int id);
HWND wasabiApiCreateDialogParam(int templateName, HWND parent, DLGPROC proc, LPARAM initParam);
