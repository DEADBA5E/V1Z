#pragma once

#include "device.h"

#include <cstring>
#include <set>

class Recorder : public Backend {
public:
    void draw(Device &device, const DrawCall &call) override;
    void clear(Device &device, DWORD flags, D3DCOLOR color, float z) override;
    void unlocked(Device &device, Surface *surface, DWORD flags) override;
    void unlockedVolume(Device &device, VolumeTexture *volume) override;
    void stretch(Device &device, Surface *src, const RECT *srcRect, Surface *dst, const RECT *dstRect, D3DTEXTUREFILTERTYPE filter) override;
    void readback(Device &device, Surface *src, Surface *dst) override;
    void shaderCreated(Device &device, bool pixel, const std::vector<DWORD> &code, uint64_t hash) override;
    void present(Device &device) override;

private:
    std::set<uint64_t> shaders;
};

std::vector<uint32_t> d3dbc_samplers(const std::vector<DWORD> &code);
bool d3d9_write_notes(const std::string &path);
