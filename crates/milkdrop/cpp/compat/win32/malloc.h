#pragma once
#ifdef __ANDROID__
#include_next <malloc.h>
#else
#include <windows.h>
#endif
