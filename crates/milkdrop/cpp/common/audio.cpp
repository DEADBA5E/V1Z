#include "audio.h"

#include <cmath>
#include <cstdio>

static const double pi = 3.14159265358979323846;

static int16_t toPcm(double v) {
    v = std::fmax(-1.0, std::fmin(1.0, v));
    return static_cast<int16_t>(std::lrint(v * 32767.0));
}

static double noise(int64_t n) {
    uint32_t x = static_cast<uint32_t>(n) * 2654435761u;
    x ^= x >> 15;
    x *= 2246822519u;
    x ^= x >> 13;
    return (x & 0xffff) / 32768.0 - 1.0;
}

bool AudioSource::open(const std::string &spec, std::string &error) {
    if (spec == "silence") {
        kind = Kind::Silence;
    } else if (spec == "sine") {
        kind = Kind::Sine;
    } else if (spec == "pulse") {
        kind = Kind::Pulse;
    } else {
        FILE *f = std::fopen(spec.c_str(), "rb");
        if (!f) {
            error = "cannot open audio file " + spec + " (expected silence, sine, pulse or a raw s16le stereo 48 kHz file)";
            return false;
        }
        int16_t frame[2];
        while (std::fread(frame, sizeof(frame), 1, f) == 1) {
            const unsigned char *b = reinterpret_cast<const unsigned char *>(frame);
            pcm.push_back(static_cast<int16_t>(b[0] | (b[1] << 8)));
            pcm.push_back(static_cast<int16_t>(b[2] | (b[3] << 8)));
        }
        std::fclose(f);
        kind = Kind::File;
    }
    return true;
}

void AudioSource::sample(int64_t n, int16_t &left, int16_t &right) const {
    if (n < 0) {
        left = right = 0;
        return;
    }
    double t = static_cast<double>(n) / sampleRate;
    switch (kind) {
    case Kind::Silence:
        left = right = 0;
        return;
    case Kind::Sine:
        left = toPcm(0.5 * std::sin(2 * pi * 220.0 * t));
        right = toPcm(0.5 * std::sin(2 * pi * 330.0 * t));
        return;
    case Kind::Pulse: {
        const double beat = 0.5;
        double phase = std::fmod(t, beat);
        double kickPhase = 2 * pi * (45.0 * phase + 110.0 * (1.0 - std::exp(-phase * 30.0)) / 30.0);
        double kick = 0.9 * std::sin(kickPhase) * std::exp(-phase * 7.0);
        double hatPhase = std::fmod(t + beat / 2, beat);
        double hat = noise(n) * std::exp(-hatPhase * 60.0) * 0.35;
        double bar = std::fmod(t, beat * 8);
        double chord = 0.08 * (std::sin(2 * pi * 440.0 * t) + std::sin(2 * pi * 554.37 * t) + std::sin(2 * pi * (bar < beat * 4 ? 659.25 : 739.99) * t));
        left = toPcm(kick + hat + chord);
        right = toPcm(kick - hat + chord);
        return;
    }
    case Kind::File: {
        size_t i = static_cast<size_t>(n) * 2;
        if (i + 1 >= pcm.size()) {
            left = right = 0;
            return;
        }
        left = pcm[i];
        right = pcm[i + 1];
        return;
    }
    }
}

void AudioSource::window(int64_t end, unsigned char *left, unsigned char *right) const {
    for (int i = 0; i < windowSize; i++) {
        int16_t l, r;
        sample(end - windowSize + i, l, r);
        left[i] = static_cast<unsigned char>(static_cast<signed char>(l / 256));
        right[i] = static_cast<unsigned char>(static_cast<signed char>(r / 256));
    }
}

void AudioSource::samples(int64_t begin, int count, float *stereo) const {
    for (int i = 0; i < count; i++) {
        int16_t l, r;
        sample(begin + i, l, r);
        stereo[2 * i] = l / 32768.0f;
        stereo[2 * i + 1] = r / 32768.0f;
    }
}
