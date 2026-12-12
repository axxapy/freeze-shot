#include <hyprlang.hpp>
#include <algorithm>
#include <cstdint>
#include <cstdio>
#include <cstdlib>
#include <cstring>
#include <filesystem>
#include <stdexcept>
#include <vector>

namespace fs = std::filesystem;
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
    std::vector<fs::path> files;
    // libhyprlang 0.6.8 shares its first-error state across parseFile calls,
    // so the parent may report success after a nested file failed.
    std::string sourceError;
    // Hyprlang's synchronous keyword callbacks have no user-data parameter.
    static thread_local Parser* active;

    explicit Parser(const char* defaults) : config(defaults, {.pathIsStream = true}) {
        for (auto key : {"general:timeout", "selection:drag_threshold", "appearance:border_color",
                         "appearance:background_color", "appearance:border_width", "clipboard:enabled",
                         "notifications:enabled", "notifications:thumbnail", "notifications:annotation_action"})
            config.addConfigValue(key, INT{0});
        for (auto key : {"appearance:cursor", "output:directory", "output:filename", "output:format",
                         "clipboard:command", "annotation:command"})
            config.addConfigValue(key, "");
        config.registerHandler(source, "source", {});
        config.commence();
        active = this;
    }
    ~Parser() { active = nullptr; }

    static Hyprlang::CParseResult source(const char*, const char* value) {
        Hyprlang::CParseResult result;
        if (!active->sourceError.empty())
            return result;
        try {
            auto& stack = active->files;
            if (stack.empty() || stack.size() >= 32)
                throw std::runtime_error("source nesting limit reached");
            fs::path path(value);
            if (path.string().starts_with("~/")) {
                const char* home = std::getenv("HOME");
                if (!home || !*home)
                    throw std::runtime_error("HOME is not set");
                path = fs::path(home) / path.string().substr(2);
            }
            path = fs::canonical(stack.back().parent_path() / path);
            if (!fs::is_regular_file(path))
                throw std::runtime_error("not a regular file: " + path.string());
            if (std::find(stack.begin(), stack.end(), path) != stack.end())
                throw std::runtime_error("recursive source: " + path.string());
            // Track the active chain, not all previously parsed files: a later
            // source may intentionally apply the same settings again.
            stack.push_back(path);
            struct Pop {
                std::vector<fs::path>& stack;
                ~Pop() { stack.pop_back(); }
            } pop{stack};
            const auto parsed = active->config.parseFile(path.c_str());
            if (parsed.error && active->sourceError.empty()) {
                active->sourceError = parsed.getError();
                result.setError(active->sourceError.c_str());
            }
        } catch (const std::exception& e) {
            result.setError(e.what());
        }
        return result;
    }

    void load(const char* path, Settings& out) {
        // The shipped example is the single source of truth for built-in defaults.
        const auto result = config.parse();
        if (result.error)
            throw std::runtime_error(result.getError());
        if (*path) {
            const auto root = fs::canonical(path);
            files.push_back(root);
            const auto user = config.parseFile(root.c_str());
            if (!sourceError.empty())
                throw std::runtime_error(sourceError);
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
thread_local Parser* Parser::active = nullptr;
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
