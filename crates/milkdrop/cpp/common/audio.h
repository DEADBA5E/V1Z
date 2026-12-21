#pragma once

#include <cstdint>
#include <string>
#include <vector>

class AudioSource {
public:
    static constexpr int sampleRate = 48000;
    static constexpr int windowSize = 576;

    bool open(const std::string &spec, std::string &error);
    void window(int64_t end, unsigned char *left, unsigned char *right) const;
    void samples(int64_t begin, int count, float *stereo) const;

private:
    enum class Kind { Silence, Sine, Pulse, File };

    void sample(int64_t n, int16_t &left, int16_t &right) const;

    Kind kind = Kind::Silence;
    std::vector<int16_t> pcm;
};
