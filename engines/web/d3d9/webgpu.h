#pragma once

#include "device.h"

Backend *webgpu_backend(bool notes);
void webgpu_write_frame(Device *device, const char *path);
