// Native Hyprlang settings only. No application-defined keyword handlers.
#include <hyprlang.hpp>
#include <cstdint>
#include <cstdio>
#include <cstring>
#include <stdexcept>

using Hyprlang::INT;

namespace {
// Mirrored in config.rs. Copy every string before destroying the parser.
struct Settings {
    int64_t timeout, threshold, border, background, width;
    int64_t clipboard, notifications, thumbnail, action;
    char cursor[32], directory[4096], filename[4096], format[32];
    char copy_command[4096], annotation_command[4096];
};

struct Parser {
    Hyprlang::CConfig config;

    explicit Parser(const char* defaults) : config(defaults, {.pathIsStream = true}) {
        for (auto key : {"general:timeout", "selection:drag_threshold", "appearance:border_color",
                         "appearance:background_color", "appearance:border_width", "clipboard:enabled",
                         "notifications:enabled", "notifications:thumbnail", "notifications:annotation_action"})
            config.addConfigValue(key, INT{0});
        for (auto key : {"appearance:cursor", "output:directory", "output:filename", "output:format",
                         "clipboard:command", "annotation:command"})
            config.addConfigValue(key, "");
        config.commence();
    }
    void load(const char* path, Settings& out) {
        // The shipped example is the single source of truth for built-in defaults.
        const auto result = config.parse();
        if (result.error)
            throw std::runtime_error(result.getError());
        if (*path) {
            const auto user = config.parseFile(path);
            if (user.error)
                throw std::runtime_error(user.getError());
        }
        auto number = [this](const char* key) { return std::any_cast<INT>(config.getConfigValue(key)); };
        auto text = [this](const char* key, auto& target) {
            const auto s = std::any_cast<Hyprlang::STRING>(config.getConfigValue(key));
            if (!s || std::strlen(s) >= sizeof(target))
                throw std::runtime_error(std::string(key) + " missing or too long");
            std::strcpy(target, s);
        };
        out.timeout = number("general:timeout");
        out.threshold = number("selection:drag_threshold");
        out.border = number("appearance:border_color");
        out.background = number("appearance:background_color");
        out.width = number("appearance:border_width");
        out.clipboard = number("clipboard:enabled");
        out.notifications = number("notifications:enabled");
        out.thumbnail = number("notifications:thumbnail");
        out.action = number("notifications:annotation_action");
        text("appearance:cursor", out.cursor);
        text("output:directory", out.directory);
        text("output:filename", out.filename);
        text("output:format", out.format);
        text("clipboard:command", out.copy_command);
        text("annotation:command", out.annotation_command);
    }
};
} // namespace

extern "C" int freeze_shot_config(const char* defaults, const char* path, Settings* out,
                                  size_t size, char* error, size_t capacity) noexcept {
    try {
        if (size != sizeof(Settings))
            throw std::runtime_error("configuration ABI mismatch");
        Parser(defaults).load(path, *out);
        return 0;
    } catch (const std::exception& e) {
        std::snprintf(error, capacity, "%s", e.what());
    } catch (...) {
        std::snprintf(error, capacity, "unknown libhyprlang error");
    }
    return 1;
}
