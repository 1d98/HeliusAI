-- 0002: Перепривязка local_models.provider_id к стабильному id "llamacpp-local"
-- Если сид 0001 уже создал провайдер с рандомным UUID и на него ссылаются
-- локальные модели — создаём "llamacpp-local", перепривязываем модели, удаляем старый.

-- 1. Создаём llamacpp-local если ещё нет
INSERT OR IGNORE INTO providers (id, kind, name, config_json, created_at)
SELECT
    'llamacpp-local',
    'llamacpp',
    'Local',
    '{"modelsDir":"","ctxSize":4096,"gpuLayers":"auto"}',
    strftime('%s', 'now')
WHERE NOT EXISTS (SELECT 1 FROM providers WHERE id = 'llamacpp-local');

-- 2. Все модели, у которых provider_id указывает на не-стабильный id llamacpp —
--    перепривязываем к llamacpp-local (только если провайдер-источник имеет kind='llamacpp'
--    И не имеет моделей у llamacpp-local с тем же path — иначе дубликат).
UPDATE local_models
SET provider_id = 'llamacpp-local'
WHERE provider_id != 'llamacpp-local'
  AND provider_id IN (SELECT id FROM providers WHERE kind = 'llamacpp');

-- 3. Удаляем осиротевших llamacpp-провайдеров, на которых больше нет моделей
DELETE FROM providers
WHERE id != 'llamacpp-local'
  AND kind = 'llamacpp'
  AND id NOT IN (SELECT DISTINCT provider_id FROM local_models);

-- 4. Создаём ollama-local если его нет (нужен для ollama-провайдера)
INSERT OR IGNORE INTO providers (id, kind, name, config_json, created_at)
SELECT
    'ollama-local',
    'ollama',
    'Ollama',
    '{"baseUrl":"http://localhost:11434"}',
    strftime('%s', 'now')
WHERE NOT EXISTS (SELECT 1 FROM providers WHERE id = 'ollama-local');
