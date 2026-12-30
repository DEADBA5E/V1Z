#pragma once

#ifdef __cplusplus
#include <algorithm>
#include <chrono>
#include <cmath>
#include <condition_variable>
#include <cstdio>
#include <cstdlib>
#include <cstring>
#include <cwchar>
#include <list>
#include <map>
#include <memory>
#include <mutex>
#include <string>
#include <vector>
#endif

#include <windows.h>
#include <d3d9.h>

#ifdef __cplusplus
extern "C" {
#endif

int md3_rand(void);
void md3_srand(unsigned int seed);
BOOL md3_query_performance_counter(LARGE_INTEGER *count);
BOOL md3_query_performance_frequency(LARGE_INTEGER *frequency);
DWORD md3_time_get_time(void);

#ifdef __cplusplus
}
#endif

#ifdef __cplusplus
inline float md3_sinf(float x) { return static_cast<float>(std::sin(static_cast<double>(x))); }
inline float md3_cosf(float x) { return static_cast<float>(std::cos(static_cast<double>(x))); }
inline float md3_tanf(float x) { return static_cast<float>(std::tan(static_cast<double>(x))); }
inline float md3_atan2f(float y, float x) { return static_cast<float>(std::atan2(static_cast<double>(y), static_cast<double>(x))); }
inline float md3_powf(float x, float y) { return static_cast<float>(std::pow(static_cast<double>(x), static_cast<double>(y))); }
inline float md3_expf(float x) { return static_cast<float>(std::exp(static_cast<double>(x))); }
inline float md3_logf(float x) { return static_cast<float>(std::log(static_cast<double>(x))); }
#define sinf md3_sinf
#define cosf md3_cosf
#define tanf md3_tanf
#define atan2f md3_atan2f
#define powf md3_powf
#define expf md3_expf
#define logf md3_logf
#endif

#define rand md3_rand
#define srand md3_srand
#define QueryPerformanceCounter md3_query_performance_counter
#define QueryPerformanceFrequency md3_query_performance_frequency
#define timeGetTime md3_time_get_time

#ifndef max
#define max(a, b) (((a) > (b)) ? (a) : (b))
#endif
#ifndef min
#define min(a, b) (((a) < (b)) ? (a) : (b))
#endif

#define _swprintf_l(buffer, format, locale, ...) swprintf(buffer, format, __VA_ARGS__)
#define _swscanf_l(buffer, format, locale, ...) swscanf(buffer, format, __VA_ARGS__)

#if defined(_WIN64) && !defined(GWL_WNDPROC)
#define GWL_WNDPROC GWLP_WNDPROC
#endif
