#pragma once

#include <cstdint>
#include <memory>
#include <mutex>
#include <string>
#include <vector>

namespace Stride::Bridge::Drawing {

enum class DrawingType : std::uint8_t
{
    Line = 0,
    Text = 1,
    Image = 2,
    Circle = 3,
    Square = 4,
    Quad = 5,
    Triangle = 6
};

struct Vec2
{
    float x = 0.0f;
    float y = 0.0f;
};

struct Color3
{
    float r = 1.0f;
    float g = 1.0f;
    float b = 1.0f;
};

struct DecodedImageData
{
    std::uint64_t revision = 0;
    int width = 0;
    int height = 0;
    std::vector<std::uint8_t> rgbaPixels;
};

struct DrawingObject
{
    std::uint64_t id = 0;
    std::uint64_t creationOrder = 0;
    DrawingType type = DrawingType::Line;
    bool exists = true;

    // Common properties
    bool visible = false;
    int zIndex = 0;
    float transparency = 1.0f; // 1.0 = opaque, 0.0 = fully transparent
    Color3 color{1.0f, 1.0f, 1.0f};

    // Line / Circle / Square / Quad / Triangle
    float thickness = 1.0f;
    bool filled = false;

    // Line
    Vec2 from{};
    Vec2 to{};

    // Text / Image / Circle / Square
    Vec2 position{};
    Vec2 size{};

    // Text
    std::string text;
    float textSize = 16.0f;
    bool center = false;
    bool outline = false;
    Color3 outlineColor{0.0f, 0.0f, 0.0f};
    int font = 0; // 0=UI, 1=System, 2=Plex, 3=Monospace

    // Circle
    float radius = 0.0f;
    int numSides = 64;

    // Image / Square
    float rounding = 0.0f;

    // Image
    std::string rawImageData;
    std::shared_ptr<const DecodedImageData> decodedImage;
    std::string uri;

    // Quad / Triangle
    Vec2 pointA{};
    Vec2 pointB{};
    Vec2 pointC{};
    Vec2 pointD{};
};

struct DrawingRenderSnapshotItem
{
    std::uint64_t id = 0;
    std::uint64_t creationOrder = 0;
    DrawingType type = DrawingType::Line;
    int zIndex = 0;
    float transparency = 1.0f;
    Color3 color{1.0f, 1.0f, 1.0f};
    float thickness = 1.0f;
    bool filled = false;
    Vec2 from{};
    Vec2 to{};
    Vec2 position{};
    Vec2 size{};
    std::string text;
    float textSize = 16.0f;
    bool center = false;
    bool outline = false;
    Color3 outlineColor{0.0f, 0.0f, 0.0f};
    int font = 0;
    float radius = 0.0f;
    int numSides = 64;
    float rounding = 0.0f;
    std::shared_ptr<const DecodedImageData> decodedImage;
    Vec2 pointA{};
    Vec2 pointB{};
    Vec2 pointC{};
    Vec2 pointD{};
};

class DrawingStore
{
public:
    static DrawingStore& Instance();

    std::shared_ptr<DrawingObject> Create(DrawingType type);
    std::shared_ptr<DrawingObject> FindById(std::uint64_t id) const;
    void Destroy(const std::shared_ptr<DrawingObject>& object);
    void DestroyById(std::uint64_t id);
    void ClearAll();

    bool SetImageData(const std::shared_ptr<DrawingObject>& object, const std::string& bytes);
    Vec2 MeasureTextBounds(const std::string& text, float size, int font) const;

    std::vector<DrawingRenderSnapshotItem> SnapshotVisibleSorted() const;
    std::uint64_t GetClearEpoch() const noexcept;

    std::mutex& Mutex() const noexcept { return mutex_; }

private:
    DrawingStore() = default;

    mutable std::mutex mutex_;
    std::vector<std::shared_ptr<DrawingObject>> objects_;
    std::uint64_t nextId_ = 1;
    std::uint64_t nextOrder_ = 1;
    std::uint64_t nextImageRevision_ = 1;
    std::uint64_t clearEpoch_ = 0;
};

const char* DrawingTypeName(DrawingType type) noexcept;
bool TryParseDrawingType(const char* name, DrawingType& outType) noexcept;

} // namespace Stride::Bridge::Drawing
