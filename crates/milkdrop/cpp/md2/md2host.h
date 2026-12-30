#pragma once

#include <d3d9.h>

void md2_set_host_device(LPDIRECT3DDEVICE9 device, const D3DPRESENT_PARAMETERS *pp, HWND window);
bool md2_resize_host(const D3DPRESENT_PARAMETERS *pp);
