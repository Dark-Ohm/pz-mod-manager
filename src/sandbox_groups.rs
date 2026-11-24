//! Раскладка полей SandboxVars по разделам и подразделам — только для навигации в GUI.
//! Ключ `(category, key)`, по которому значения читаются и пишутся в файл, не меняется:
//! это лишь второй слой поверх вложенных таблиц Lua (в корне лежат сотни плоских ключей).
use crate::sandbox::{Field, ROOT};
use std::collections::HashMap;
use std::sync::LazyLock;

pub const ZOMBIES: &str = "Зомби";
pub const WORLD: &str = "Мир и время";
pub const WEATHER: &str = "Погода и природа";
pub const LOOT: &str = "Лут";
pub const FOOD: &str = "Еда и фермерство";
pub const VEHICLES: &str = "Транспорт";
pub const ANIMALS: &str = "Животные";
pub const PLAYER: &str = "Персонаж";
pub const SKILLS: &str = "Навыки и обучение";
pub const COMBAT: &str = "Бой и оружие";
pub const MODS: &str = "Моды";
pub const OTHER: &str = "Прочее";

/// Порядок разделов в списке слева
pub const SECTIONS: &[&str] = &[ZOMBIES, WORLD, WEATHER, LOOT, FOOD, VEHICLES, ANIMALS, PLAYER, SKILLS, COMBAT, MODS, OTHER];

const LOOT_PER_CATEGORY: &str = "Количество по категориям";
const LOOT_RARITY: &str = "Редкость";
const GENERATORS: &str = "Генераторы";
const PLANTS: &str = "Растения";
const FIREARMS: &str = "Огнестрельное оружие";
/// Настройки мода, не попавшие ни в одну группу по префиксу
pub const GENERAL: &str = "Общее";

/// Ключи корня SandboxVars: (раздел, подраздел, ключи через пробел).
/// Порядок строк задаёт порядок подразделов внутри раздела.
const KEYS: &[(&str, &str, &str)] = &[
    (ZOMBIES, "Появление", "Zombies Distribution ZombieVoronoiNoise ZombieRespawn ZombieMigrate"),
    (ZOMBIES, "Поведение", "ZombieAttractionMultiplier ZombieHealthImpact"),
    (WORLD, "Время", "DayLength StartYear StartMonth StartDay StartTime DayNightCycle TimeSinceApo NightDarkness NightLength"),
    (WORLD, "Вода и электричество", "WaterShut WaterShutModifier ElecShut ElecShutModifier LightBulbLifespan"),
    (WORLD, GENERATORS, "GeneratorFuelConsumption GeneratorSpawning GeneratorTileRange GeneratorVerticalPowerRange AllowExteriorGenerator"),
    (WORLD, "Здания", "Alarm AlarmDecay AlarmDecayModifier LockedHouses SurvivorHouseChance"),
    (WORLD, "События", "Helicopter MetaEvent SleepingEvent VehicleStoryChance ZoneStoryChance"),
    (WORLD, "Карта", "AnnotatedMapChance"),
    (WORLD, "Огонь, кровь и тела", "FireSpread MaximumFireFuelHours HoursForCorpseRemoval DecayingCorpseHealthImpact BloodLevel BloodSplatLifespanDays MaggotSpawn"),
    (WEATHER, "Погода", "ClimateCycle FogCycle Temperature Rain MaxFogIntensity MaxRainFxIntensity EnableSnowOnGround"),
    (WEATHER, "Природа", "ErosionSpeed ErosionDays NatureAbundance FishAbundance ClayLakeChance ClayRiverChance"),
    (
        LOOT,
        LOOT_PER_CATEGORY,
        "FoodLootNew LiteratureLootNew SkillBookLoot RecipeResourceLoot MedicalLootNew SurvivalGearsLootNew CannedFoodLootNew WeaponLootNew \
         RangedWeaponLootNew AmmoLootNew MechanicsLootNew OtherLootNew ClothingLootNew ContainerLootNew KeyLootNew MediaLootNew MementoLootNew \
         CookwareLootNew MaterialLootNew FarmingLootNew ToolLootNew RollsMultiplier",
    ),
    (LOOT, LOOT_RARITY, "InsaneLootFactor ExtremeLootFactor RareLootFactor NormalLootFactor CommonLootFactor AbundantLootFactor"),
    (
        LOOT,
        "Респавн и удаление",
        "SeenHoursPreventLootRespawn HoursForLootRespawn MaxItemsForLootRespawn ConstructionPreventsLootRespawn WorldItemRemovalList \
         HoursForWorldItemRemoval ItemRemovalListBlacklistToggle LootItemRemovalList RemoveStoryLoot RemoveZombieLoot ZombiePopLootEffect",
    ),
    (LOOT, "Разграбленность", "MaximumLooted DaysUntilMaximumLooted RuralLooted MaximumDiminishedLoot DaysUntilMaximumDiminishedLoot MaximumLootedBuildingRooms"),
    (FOOD, PLANTS, "Farming CompostTime PlantResilience PlantAbundance KillInsideCrops PlantGrowingSeasons PlaceDirtAboveground FarmingSpeedNew FarmingAmountNew"),
    (FOOD, "Еда и вода", "FoodRotSpeed FridgeFactor DaysForRottenFoodRemoval Nutrition EnablePoisoning EnableTaintedWaterText"),
    (
        VEHICLES,
        "Появление и топливо",
        "EnableVehicles CarSpawnRate ChanceHasGas InitialGas FuelStationGasInfinite FuelStationGasMin FuelStationGasMax FuelStationGasEmptyChance \
         LockedCar RecentlySurvivorVehicles TrafficJam",
    ),
    (VEHICLES, "Езда и повреждения", "CarGasConsumption CarGeneralCondition CarDamageOnImpact DamageToPlayerFromHitByACar PlayerDamageFromCrash VehicleEasyUse"),
    (VEHICLES, "Сирены и сигнализация", "CarAlarm SirenShutoffHours SirenEffectsZombies"),
    (ANIMALS, "Разведение и скот", "AnimalPregnancyTime AnimalAgeModifier AnimalMilkIncModifier AnimalWoolIncModifier AnimalEggHatch AnimalMatingSeason AnimalGrassRegrowTime AnimalRanchChance"),
    (ANIMALS, "Дикие животные", "AnimalStatsModifier AnimalMetaStatsModifier AnimalMetaPredator AnimalSoundAttractZombies AnimalTrackChance AnimalPathChance"),
    (ANIMALS, "Крысы", "MaximumRatIndex DaysUntilMaximumRatIndex"),
    (PLAYER, "Старт", "CharacterFreePoints ConstructionBonusPoints StarterKit NegativeTraitsPenalty AllClothesUnlocked"),
    (PLAYER, "Здоровье и усталость", "StatsDecrease EndRegen BoneFracture InjurySeverity MuscleStrainFactor DiscomfortFactor WoundInfectionFactor"),
    (PLAYER, "Одежда", "ClothingDegradation NoBlackClothes"),
    (PLAYER, "Движение", "EasyClimbing AttackBlockMovements"),
    (SKILLS, "Обучение", "MetaKnowledge SeeNotLearntRecipe LevelForMediaXPCutoff LevelForDismantleXPCutoff LiteratureCooldown MinutesPerPage"),
    (COMBAT, "Ближний бой", "MultiHitZombies RearVulnerability"),
    (COMBAT, FIREARMS, "FirearmUseDamageChance FirearmNoiseMultiplier FirearmJamMultiplier FirearmMoodleMultiplier FirearmWeatherMultiplier FirearmHeadGearEffect"),
];

/// Вложенные таблицы самой игры: (имя таблицы, раздел, подраздел). Остальные таблицы — от модов.
const TABLES: &[(&str, &str, &str)] = &[
    ("ZombieLore", ZOMBIES, "Повадки (ZombieLore)"),
    ("ZombieConfig", ZOMBIES, "Популяция (ZombieConfig)"),
    ("Basement", WORLD, "Здания"),
    ("Map", WORLD, "Карта"),
    ("MultiplierConfig", SKILLS, "Множители опыта (MultiplierConfig)"),
];

static INDEX: LazyLock<HashMap<&'static str, (&'static str, &'static str)>> =
    LazyLock::new(|| KEYS.iter().flat_map(|(sec, sub, keys)| keys.split_whitespace().map(move |k| (k, (*sec, *sub)))).collect());

/// Имя начинается с `prefix`, а дальше идёт заглавная буква (Car+Alarm, но не Carpet)
fn starts_word(key: &str, prefix: &str) -> bool {
    key.strip_prefix(prefix).is_some_and(|r| r.chars().next().is_some_and(char::is_uppercase))
}

/// Новые ключи будущих версий игры, которых нет в таблице, — по смыслу имени
fn guess(key: &str) -> Option<(&'static str, &'static str)> {
    Some(if starts_word(key, "Animal") {
        (ANIMALS, OTHER)
    } else if key.ends_with("LootFactor") {
        (LOOT, LOOT_RARITY)
    } else if key.ends_with("LootNew") || key.ends_with("Loot") {
        (LOOT, LOOT_PER_CATEGORY)
    } else if key.contains("Loot") {
        (LOOT, OTHER)
    } else if starts_word(key, "Firearm") {
        (COMBAT, FIREARMS)
    } else if starts_word(key, "Car") || starts_word(key, "Fuel") || starts_word(key, "Vehicle") {
        (VEHICLES, OTHER)
    } else if starts_word(key, "Zombie") {
        (ZOMBIES, OTHER)
    } else if starts_word(key, "Generator") {
        (WORLD, GENERATORS)
    } else if starts_word(key, "Plant") || starts_word(key, "Farming") {
        (FOOD, PLANTS)
    } else {
        return None;
    })
}

/// Куда ставить поле, если оно не из модов
fn place(category: &str, key: &str) -> Option<(&'static str, &'static str)> {
    if category != ROOT {
        return TABLES.iter().find(|t| t.0 == category).map(|t| (t.1, t.2));
    }
    INDEX.get(key).copied().or_else(|| guess(key))
}

/// Ключ корня от мода вида `lgd_antibodies_194_condition_anger` → мод `lgd_antibodies_194`.
/// Префикс — до числового сегмента (версии), если он есть, иначе первое слово.
fn mod_prefix(key: &str) -> Option<String> {
    let parts: Vec<&str> = key.split('_').collect();
    if parts.len() < 2 || parts[0].is_empty() {
        return None;
    }
    let end = parts.iter().skip(1).position(|p| !p.is_empty() && p.chars().all(|c| c.is_ascii_digit())).map_or(1, |i| i + 2);
    // сама настройка не может быть префиксом: `abc_def` — мод `abc`, а не `abc_def`
    Some(parts[..end.min(parts.len() - 1)].join("_"))
}

/// Первое «слово» ключа настройки мода: до `_` или до второй заглавной
/// (`Raid_Enabled` → `Raid`, `BankBoxMax` → `Bank`, `PPCZombie` → `PPC`)
fn first_word(key: &str) -> String {
    if let Some((w, _)) = key.split_once('_') {
        if !w.is_empty() {
            return w.to_string();
        }
    }
    let cs: Vec<char> = key.chars().collect();
    let mut i = 0;
    while i < cs.len() && cs[i].is_uppercase() {
        i += 1;
    }
    let end = if i >= 2 && i < cs.len() && cs[i].is_lowercase() {
        i - 1
    } else {
        while i < cs.len() && !cs[i].is_uppercase() {
            i += 1;
        }
        i
    };
    cs[..end].iter().collect()
}

/// Мелкие моды не дробим; в крупных группа — общий префикс ключей (от `MIN_GROUP` штук),
/// остальное — в «Общее». Если префиксы почти не повторяются, дробить нечем — `None`.
const MIN_FIELDS: usize = 30;
const MIN_GROUP: usize = 3;

fn split_groups(keys: &[String]) -> Vec<Option<String>> {
    let words: Vec<String> = keys.iter().map(|k| first_word(k)).collect();
    let mut counts: HashMap<&str, usize> = HashMap::new();
    for w in &words {
        *counts.entry(w).or_default() += 1;
    }
    let covered: usize = counts.values().filter(|n| **n >= MIN_GROUP).sum();
    if keys.len() < MIN_FIELDS || covered * 2 < keys.len() {
        return vec![None; keys.len()];
    }
    words.iter().map(|w| Some(if w.is_empty() || counts[w.as_str()] < MIN_GROUP { GENERAL.to_string() } else { w.clone() })).collect()
}

/// Проставляет `section`, `sub` и `group` всем полям
pub fn assign(fields: &mut [Field]) {
    // подраздел-мод → номера его полей
    let mut mods: HashMap<String, Vec<usize>> = HashMap::new();
    for (i, f) in fields.iter_mut().enumerate() {
        f.group.clear();
        let (section, sub) = if let Some((sec, sub)) = place(&f.category, &f.key) {
            (sec.to_string(), sub.to_string())
        } else if f.category != ROOT {
            // вложенная таблица, которой нет среди таблиц игры, — это мод
            (MODS.to_string(), f.category.clone())
        } else if let Some(p) = mod_prefix(&f.key) {
            (MODS.to_string(), p)
        } else {
            (OTHER.to_string(), OTHER.to_string())
        };
        if section == MODS {
            mods.entry(sub.clone()).or_default().push(i);
        }
        f.section = section;
        f.sub = sub;
    }
    for idxs in mods.values() {
        let keys: Vec<String> = idxs
            .iter()
            .map(|&i| {
                let f = &fields[i];
                // у корневых ключей мода префикс-имя мода в группу не идёт
                f.key.strip_prefix(&format!("{}_", f.sub)).filter(|_| f.category == ROOT).unwrap_or(&f.key).to_string()
            })
            .collect();
        for (&i, g) in idxs.iter().zip(split_groups(&keys)) {
            fields[i].group = g.unwrap_or_default();
        }
    }
}

/// Место подраздела в разделе: сначала подразделы из таблицы по порядку, потом остальные
fn rank(section: &str, sub: &str) -> usize {
    let known = KEYS.iter().map(|r| (r.0, r.1)).chain(TABLES.iter().map(|r| (r.1, r.2)));
    known.enumerate().find(|(_, (s, b))| *s == section && *b == sub).map_or(usize::MAX, |(i, _)| i)
}

/// Настройки одной группы; у `name == ""` разбивки нет — поля показываются сразу
pub struct Group<'a> {
    pub name: &'a str,
    pub fields: Vec<&'a Field>,
}

pub struct Sub<'a> {
    pub name: &'a str,
    pub groups: Vec<Group<'a>>,
}

impl Sub<'_> {
    pub fn len(&self) -> usize {
        self.groups.iter().map(|g| g.fields.len()).sum()
    }
    pub fn fields(&self) -> impl Iterator<Item = &&Field> {
        self.groups.iter().flat_map(|g| &g.fields)
    }
}

pub struct Section<'a> {
    pub name: &'a str,
    pub subs: Vec<Sub<'a>>,
}

impl Section<'_> {
    pub fn len(&self) -> usize {
        self.subs.iter().map(Sub::len).sum()
    }
    pub fn fields(&self) -> impl Iterator<Item = &&Field> {
        self.subs.iter().flat_map(Sub::fields)
    }
}

/// Группирует поля: разделы в порядке `SECTIONS`, подразделы по `rank` (моды — по алфавиту),
/// внутри мода «Общее» первым, поля как в файле. Пустые разделы пропускаются.
pub fn group<'a>(fields: impl Iterator<Item = &'a Field>) -> Vec<Section<'a>> {
    let mut out: Vec<Section<'a>> = SECTIONS.iter().map(|n| Section { name: n, subs: vec![] }).collect();
    for f in fields {
        let Some(sec) = out.iter_mut().find(|s| s.name == f.section) else { continue };
        let sub = match sec.subs.iter().position(|s| s.name == f.sub) {
            Some(i) => &mut sec.subs[i],
            None => {
                sec.subs.push(Sub { name: &f.sub, groups: vec![] });
                sec.subs.last_mut().unwrap()
            }
        };
        match sub.groups.iter_mut().find(|g| g.name == f.group) {
            Some(g) => g.fields.push(f),
            None => sub.groups.push(Group { name: &f.group, fields: vec![f] }),
        }
    }
    out.retain(|s| !s.subs.is_empty());
    for s in &mut out {
        let name = s.name;
        if name == MODS {
            s.subs.sort_by_key(|b| b.name.to_lowercase());
        } else {
            s.subs.sort_by_key(|b| rank(name, b.name));
        }
        for b in &mut s.subs {
            b.groups.sort_by_key(|g| g.name != GENERAL);
        }
    }
    out
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::sandbox;

    fn at(fields: &[Field], cat: &str, key: &str) -> (String, String) {
        let f = fields.iter().find(|f| f.category == cat && f.key == key).unwrap_or_else(|| panic!("нет поля {cat}.{key}"));
        (f.section.clone(), f.sub.clone())
    }

    #[test]
    fn game_keys_land_in_sections_and_tables_stay_apart() {
        let src = "SandboxVars = {\n VERSION = 6,\n Zombies = 4,\n FoodLootNew = 1.0,\n CarSpawnRate = 3,\n AnimalFoo = 1,\n NewShinyKey = 1,\n \
                   ZombieLore = {\n  Speed = 2,\n },\n Map = {\n  AllowMiniMap = true,\n },\n SomeMod = {\n  Level = 1,\n },\n}\n";
        let f = sandbox::parse(src);
        assert_eq!(at(&f, ROOT, "Zombies"), (ZOMBIES.into(), "Появление".into()));
        assert_eq!(at(&f, ROOT, "FoodLootNew"), (LOOT.into(), LOOT_PER_CATEGORY.into()));
        assert_eq!(at(&f, ROOT, "CarSpawnRate"), (VEHICLES.into(), "Появление и топливо".into()));
        assert_eq!(at(&f, ROOT, "AnimalFoo"), (ANIMALS.into(), OTHER.into()), "новый ключ угадывается по имени");
        assert_eq!(at(&f, ROOT, "NewShinyKey"), (OTHER.into(), OTHER.into()));
        assert_eq!(at(&f, ROOT, "VERSION"), (OTHER.into(), OTHER.into()));
        assert_eq!(at(&f, "ZombieLore", "Speed"), (ZOMBIES.into(), "Повадки (ZombieLore)".into()));
        assert_eq!(at(&f, "Map", "AllowMiniMap"), (WORLD.into(), "Карта".into()));
        assert_eq!(at(&f, "SomeMod", "Level"), (MODS.into(), "SomeMod".into()));
        // категория для записи в файл не тронута
        assert_eq!(f.iter().find(|x| x.key == "Zombies").unwrap().category, ROOT);
    }

    #[test]
    fn mod_root_keys_belong_to_mod_by_prefix() {
        let src = "SandboxVars = {\n BAM_Server_MinSuccessChance = 1,\n lgd_x_194_general_a = 1,\n lgd_x_194_condition_anger = 1,\n}\n";
        let f = sandbox::parse(src);
        assert_eq!(at(&f, ROOT, "BAM_Server_MinSuccessChance"), (MODS.into(), "BAM".into()));
        assert_eq!(at(&f, ROOT, "lgd_x_194_condition_anger"), (MODS.into(), "lgd_x_194".into()));
        assert_eq!(at(&f, ROOT, "lgd_x_194_general_a"), (MODS.into(), "lgd_x_194".into()));
        assert!(f.iter().all(|f| f.group.is_empty()), "в мелких модах разбивки нет");
    }

    /// Мод из таблицы: `n` ключей вида `<prefix>_<i>`
    fn big_mod(parts: &[(&str, usize)], single: &[&str]) -> String {
        let mut src = String::from("SandboxVars = {\n Big = {\n");
        for (p, n) in parts {
            for i in 0..*n {
                src += &format!("  {p}_Opt{i} = 1,\n");
            }
        }
        for k in single {
            src += &format!("  {k} = 1,\n");
        }
        src + " },\n}\n"
    }

    #[test]
    fn big_mod_splits_into_groups_by_key_prefix() {
        let f = sandbox::parse(&big_mod(&[("Raid", 12), ("Car", 12), ("Talk", 9)], &["Enabled", "Preset", "BankMax"]));
        assert_eq!(at(&f, "Big", "Raid_Opt0"), (MODS.into(), "Big".into()));
        let grp = |k: &str| f.iter().find(|x| x.key == k).unwrap().group.clone();
        assert_eq!((grp("Raid_Opt3"), grp("Car_Opt1"), grp("Talk_Opt8")), ("Raid".into(), "Car".into(), "Talk".into()));
        assert_eq!((grp("Enabled"), grp("Preset"), grp("BankMax")), (GENERAL.into(), GENERAL.into(), GENERAL.into()), "одиночки идут в «Общее»");
        let g = group(f.iter());
        let m = &g[0].subs[0];
        assert_eq!(m.groups.iter().map(|x| x.name).collect::<Vec<_>>(), [GENERAL, "Raid", "Car", "Talk"], "«Общее» первым, остальные — как в файле");
        assert_eq!(m.len(), 36);
    }

    #[test]
    fn small_or_scattered_mods_stay_flat() {
        // мало ключей
        let f = sandbox::parse(&big_mod(&[("Raid", 8), ("Car", 8)], &[]));
        assert!(f.iter().all(|x| x.group.is_empty()));
        // много ключей, но общих префиксов почти нет
        let singles: Vec<String> = (0..40).map(|i| format!("Opt{}x{i}", (b'a' + (i % 26) as u8) as char)).collect();
        let refs: Vec<&str> = singles.iter().map(|s| s.as_str()).collect();
        let f = sandbox::parse(&big_mod(&[], &refs));
        assert!(f.iter().all(|x| x.group.is_empty()), "дробить нечем");
        assert_eq!(group(f.iter())[0].subs[0].groups.len(), 1);
    }

    #[test]
    fn first_word_handles_underscores_camel_case_and_acronyms() {
        for (k, w) in [("Raid_Enabled", "Raid"), ("BankBoxMax", "Bank"), ("PPCZombieSpawn", "PPC"), ("SPDOFoo", "SPDO"), ("UV", "UV"), ("Viral", "Viral"), ("lowerCase", "lower"), ("Cal_23x75", "Cal")] {
            assert_eq!(first_word(k), w, "{k}");
        }
    }

    #[test]
    fn mods_are_listed_alphabetically() {
        let src = "SandboxVars = {\n Zed = {\n  A = 1,\n },\n alpha = {\n  A = 1,\n },\n Mid = {\n  A = 1,\n },\n}\n";
        let f = sandbox::parse(src);
        let g = group(f.iter());
        assert_eq!(g[0].subs.iter().map(|s| s.name).collect::<Vec<_>>(), ["alpha", "Mid", "Zed"]);
    }

    #[test]
    fn groups_follow_curated_order_and_skip_empty() {
        let src = "SandboxVars = {\n MaximumRatIndex = 1,\n ZombieMigrate = true,\n Zombies = 4,\n ZombieAttractionMultiplier = 1.0,\n ZombieLore = {\n  Speed = 2,\n },\n}\n";
        let f = sandbox::parse(src);
        let g = group(f.iter());
        assert_eq!(g.iter().map(|s| s.name).collect::<Vec<_>>(), [ZOMBIES, ANIMALS]);
        assert_eq!(g[0].subs.iter().map(|s| s.name).collect::<Vec<_>>(), ["Появление", "Поведение", "Повадки (ZombieLore)"]);
        assert_eq!(g[0].len(), 4);
        assert_eq!(g[0].subs[0].groups[0].fields.iter().map(|f| f.key.as_str()).collect::<Vec<_>>(), ["ZombieMigrate", "Zombies"], "поля — в порядке файла");
    }

    #[test]
    fn rules_have_no_duplicate_keys_and_known_sections() {
        let mut seen = std::collections::HashSet::new();
        for (sec, _, keys) in KEYS {
            assert!(SECTIONS.contains(sec), "неизвестный раздел {sec}");
            for k in keys.split_whitespace() {
                assert!(seen.insert(k), "ключ {k} указан дважды");
            }
        }
        for (_, sec, _) in TABLES {
            assert!(SECTIONS.contains(sec), "неизвестный раздел {sec}");
        }
    }

    #[test]
    fn every_section_and_sub_name_is_translated() {
        let table = crate::i18n::en_table();
        let names = SECTIONS.iter().copied().chain(KEYS.iter().map(|r| r.1)).chain(TABLES.iter().map(|r| r.2)).chain([GENERAL]);
        for n in names {
            assert!(table.contains_key(n), "нет английского перевода: {n}");
        }
    }

    /// Только чтение: PZ_SANDBOX_FILE=<…_SandboxVars.lua> cargo test real_sandbox_grouping -- --ignored --nocapture
    #[test]
    #[ignore]
    fn real_sandbox_grouping() {
        let text = std::fs::read_to_string(std::env::var("PZ_SANDBOX_FILE").unwrap()).unwrap();
        let f = sandbox::parse(&text);
        for s in group(f.iter()) {
            println!("{} ({})", s.name, s.len());
            for b in &s.subs {
                let groups = b.groups.iter().filter(|g| !g.name.is_empty()).map(|g| format!("{} {}", g.name, g.fields.len())).collect::<Vec<_>>();
                println!("    {} ({}){}", b.name, b.len(), if groups.is_empty() { String::new() } else { format!(" — {}", groups.join(", ")) });
            }
        }
        let other = f.iter().filter(|f| f.section == OTHER).map(|f| format!("{}.{}", f.category, f.key)).collect::<Vec<_>>();
        println!("в «Прочее»: {other:?}");
    }
}
