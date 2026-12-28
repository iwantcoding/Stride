#include <Stride/Bridge/Drawing/DrawingStore.hpp>

#define STB_IMAGE_IMPLEMENTATION
#define STBI_NO_STDIO
#include <stb_image.h>

#include <algorithm>
#include <cstring>

namespace Stride::Bridge::Drawing {

DrawingStore& DrawingStore::Instance()
{
    static DrawingStore instance;
    return instance;
}

std::shared_ptr<DrawingObject> DrawingStore::Create(DrawingType type)
{
    std::lock_guard<std::mutex> lock(mutex_);
    auto obj = std::make_shared<DrawingObject>();
    obj->id = nextId_++;
    obj->creationOrder = nextOrder_++;
    obj->type = type;
    obj->exists = true;
    objects_.push_back(obj);
    return obj;
}

std::shared_ptr<DrawingObject> DrawingStore::FindById(std::uint64_t id) const
{
    if (id == 0)
    {
        return nullptr;
    }

    std::lock_guard<std::mutex> lock(mutex_);
    for (const auto& obj : objects_)
    {
        if (obj && obj->id == id && obj->exists)
        {
            return obj;
        }
    }
    return nullptr;
}

void DrawingStore::Destroy(const std::shared_ptr<DrawingObject>& object)
{
    if (!object)
    {
        return;
    }

    std::lock_guard<std::mutex> lock(mutex_);
    object->exists = false;
    object->visible = false;
    objects_.erase(
        std::remove(objects_.begin(), objects_.end(), object),
        objects_.end());
}

void DrawingStore::DestroyById(std::uint64_t id)
{
    if (id == 0)
    {
        return;
    }

    std::lock_guard<std::mutex> lock(mutex_);
    for (auto it = objects_.begin(); it != objects_.end(); ++it)
    {
        if (*it && (*it)->id == id)
        {
            (*it)->exists = false;
            (*it)->visible = false;
            objects_.erase(it);
            return;
        }
    }
}

void DrawingStore::ClearAll()
{
    std::lock_guard<std::mutex> lock(mutex_);
    for (auto& obj : objects_)
    {
        if (obj)
        {
            obj->exists = false;
            obj->visible = false;
        }
    }
    objects_.clear();
    ++clearEpoch_;
}

bool DrawingStore::SetImageData(const std::shared_ptr<DrawingObject>& object, const std::string& bytes)
{
    if (!object)
    {
        return false;
    }

    std::shared_ptr<DecodedImageData> decoded;
    if (!bytes.empty())
    {
        int width = 0;
        int height = 0;
        int channels = 0;
        stbi_uc* pixels = stbi_load_from_memory(
            reinterpret_cast<const stbi_uc*>(bytes.data()),
            static_cast<int>(bytes.size()),
            &width,
            &height,
            &channels,
            4);
        if (pixels != nullptr && width > 0 && height > 0)
        {
            decoded = std::make_shared<DecodedImageData>();
            decoded->width = width;
            decoded->height = height;
            const auto byteCount = static_cast<std::size_t>(width) * static_cast<std::size_t>(height) * 4;
            decoded->rgbaPixels.assign(pixels, pixels + byteCount);
            stbi_image_free(pixels);
        }
        else if (pixels != nullptr)
        {
            stbi_image_free(pixels);
        }
    }

    std::lock_guard<std::mutex> lock(mutex_);
    if (!object->exists)
    {
        return false;
    }

    object->rawImageData = bytes;
    if (decoded)
    {
        decoded->revision = nextImageRevision_++;
        object->decodedImage = std::move(decoded);
        if (object->size.x <= 0.0f && object->size.y <= 0.0f)
        {
            object->size.x = static_cast<float>(object->decodedImage->width);
            object->size.y = static_cast<float>(object->decodedImage->height);
        }
        return true;
    }

    object->decodedImage.reset();
    return bytes.empty();
}

Vec2 DrawingStore::MeasureTextBounds(const std::string& text, float size, int /*font*/) const
{
    if (text.empty() || size <= 0.0f)
    {
        return Vec2{0.0f, 0.0f};
    }

    float maxLineWidth = 0.0f;
    float currentWidth = 0.0f;
    int lineCount = 1;
    const float approxCharWidth = size * 0.55f;

    for (char ch : text)
    {
        if (ch == '\n')
        {
            maxLineWidth = std::max(maxLineWidth, currentWidth);
            currentWidth = 0.0f;
            ++lineCount;
        }
        else if (ch != '\r')
        {
            currentWidth += approxCharWidth;
        }
    }
    maxLineWidth = std::max(maxLineWidth, currentWidth);

    return Vec2{maxLineWidth, size * static_cast<float>(lineCount)};
}

std::vector<DrawingRenderSnapshotItem> DrawingStore::SnapshotVisibleSorted() const
{
    std::vector<DrawingRenderSnapshotItem> out;
    {
        std::lock_guard<std::mutex> lock(mutex_);
        out.reserve(objects_.size());
        for (const auto& obj : objects_)
        {
            if (!obj || !obj->exists || !obj->visible || obj->transparency <= 0.0f)
            {
                continue;
            }

            DrawingRenderSnapshotItem item;
            item.id = obj->id;
            item.creationOrder = obj->creationOrder;
            item.type = obj->type;
            item.zIndex = obj->zIndex;
            item.transparency = obj->transparency;
            item.color = obj->color;
            item.thickness = obj->thickness;
            item.filled = obj->filled;
            item.from = obj->from;
            item.to = obj->to;
            item.position = obj->position;
            item.size = obj->size;
            item.text = obj->text;
            item.textSize = obj->textSize;
            item.center = obj->center;
            item.outline = obj->outline;
            item.outlineColor = obj->outlineColor;
            item.font = obj->font;
            item.radius = obj->radius;
            item.numSides = obj->numSides;
            item.rounding = obj->rounding;
            item.decodedImage = obj->decodedImage;
            item.pointA = obj->pointA;
            item.pointB = obj->pointB;
            item.pointC = obj->pointC;
            item.pointD = obj->pointD;
            out.push_back(std::move(item));
        }
    }

    std::stable_sort(
        out.begin(),
        out.end(),
        [](const DrawingRenderSnapshotItem& a, const DrawingRenderSnapshotItem& b) {
            if (a.zIndex != b.zIndex)
            {
                return a.zIndex < b.zIndex;
            }
            return a.creationOrder < b.creationOrder;
        });

    return out;
}

std::uint64_t DrawingStore::GetClearEpoch() const noexcept
{
    std::lock_guard<std::mutex> lock(mutex_);
    return clearEpoch_;
}

const char* DrawingTypeName(DrawingType type) noexcept
{
    switch (type)
    {
        case DrawingType::Line: return "Line";
        case DrawingType::Text: return "Text";
        case DrawingType::Image: return "Image";
        case DrawingType::Circle: return "Circle";
        case DrawingType::Square: return "Square";
        case DrawingType::Quad: return "Quad";
        case DrawingType::Triangle: return "Triangle";
    }
    return "Unknown";
}

bool TryParseDrawingType(const char* name, DrawingType& outType) noexcept
{
    if (name == nullptr)
    {
        return false;
    }

    if (std::strcmp(name, "Line") == 0)
    {
        outType = DrawingType::Line;
        return true;
    }
    if (std::strcmp(name, "Text") == 0)
    {
        outType = DrawingType::Text;
        return true;
    }
    if (std::strcmp(name, "Image") == 0)
    {
        outType = DrawingType::Image;
        return true;
    }
    if (std::strcmp(name, "Circle") == 0)
    {
        outType = DrawingType::Circle;
        return true;
    }
    if (std::strcmp(name, "Square") == 0)
    {
        outType = DrawingType::Square;
        return true;
    }
    if (std::strcmp(name, "Quad") == 0)
    {
        outType = DrawingType::Quad;
        return true;
    }
    if (std::strcmp(name, "Triangle") == 0)
    {
        outType = DrawingType::Triangle;
        return true;
    }

    return false;
}

} // namespace Stride::Bridge::Drawing
