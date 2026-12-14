-- Balanced Bites, Menu-data.xlsx. One-time import. Prices in paise.
ALTER TABLE menu_items ADD COLUMN bundled_image text;
ALTER TABLE menu_addons ADD COLUMN group_name text;
INSERT INTO menu_categories(name,slug,sort_order) VALUES
('Value Packed Combos','value-packed-combos',0),
('Overnight Delight','overnight-delight',1),
('Fruit Bowl','fruit-bowl',2),
('Healthy Omelettes','healthy-omelettes',3),
('Rice Bowls','rice-bowls',4),
('Salads','salads',5),
('Healthy Chaats','healthy-chaats',6),
('Juices and Drinks','juices-and-drinks',7) ON CONFLICT (name) DO NOTHING;

-- Catalogue 828042279
WITH dish AS (
  INSERT INTO menu_items(category_id,name,description,bundled_image,dietary_tags,is_veg)
  SELECT id,'Sunrise Protein Platter','Kick-start your day with creamy fruit and nut overnight oats, two perfectly cooked eggs and a refreshing assortment of fresh seasonal fruits. A wholesome combination of protein, complex carbohydrates, dietary fibre and healthy fats for a nourishing and energizing breakfast.','/dishes/sunrise-protein-platter.webp',ARRAY['Egg'],false
  FROM menu_categories WHERE name='Value Packed Combos'
  RETURNING id
), extras AS (
  INSERT INTO menu_addons(menu_item_id,group_name,name,price_cents)
  SELECT dish.id,a.* FROM dish CROSS JOIN (VALUES
    ('Boosters','Unsweetened Peanut Butter',4900),
    ('Boosters','Chocolate Whey Protein',8900),
    ('Protein Power-Up','Extra Egg - 50g',3900),
    ('Protein Power-Up','Extra Paneer - 50g',6900),
    ('Protein Power-Up','Extra Chicken - 50g',7900)
  ) a
)
INSERT INTO menu_variants(menu_item_id,name,price_direct_cents,price_aggregator_cents,is_default)
SELECT dish.id,v.* FROM dish CROSS JOIN (VALUES
  ('Regular Milk',39900,39900,true),
  ('Oats Milk',43900,43900,false),
  ('Almond Milk',44900,44900,false)
) v;

-- Catalogue 827445897
WITH dish AS (
  INSERT INTO menu_items(category_id,name,description,bundled_image,dietary_tags,is_veg)
  SELECT id,'Morning Glow Combo','Start your day fresh with our wholesome Morning Glow Combo! Enjoy creamy Orchard Fruit & Nuts Overnight Oats topped with banana, crunchy nuts, seeds and granola, paired with refreshing ABC Juice made with apple, beetroot and carrot. A delicious breakfast combination to brighten your day.','/dishes/morning-glow-combo.webp',ARRAY['Veg'],true
  FROM menu_categories WHERE name='Value Packed Combos'
  RETURNING id
), extras AS (
  INSERT INTO menu_addons(menu_item_id,group_name,name,price_cents)
  SELECT dish.id,a.* FROM dish CROSS JOIN (VALUES
    ('Boosters','Unsweetened Peanut Butter',4900),
    ('Boosters','Chocolate Whey Protein',8900)
  ) a
)
INSERT INTO menu_variants(menu_item_id,name,price_direct_cents,price_aggregator_cents,is_default)
SELECT dish.id,v.* FROM dish CROSS JOIN (VALUES
  ('Regular Milk',34900,34900,true),
  ('Oats Milk',38900,38900,false),
  ('Almond Milk',39900,39900,false)
) v;

-- Catalogue 827451478
WITH dish AS (
  INSERT INTO menu_items(category_id,name,description,bundled_image,dietary_tags,is_veg)
  SELECT id,'Power Breakfast Combo','Power up your mornings with our delicious Power Breakfast Combo! Enjoy creamy Classic Fruit & Nut Chia Pudding loaded with fresh banana, apple, crunchy nuts and granola, paired with our rich Choco-nana Muscle Fuel shake made with chocolate whey protein, banana and toned milk. A wholesome, protein-packed breakfast to fuel your day!','/dishes/power-breakfast-combo.webp',ARRAY['Veg'],true
  FROM menu_categories WHERE name='Value Packed Combos'
  RETURNING id
), extras AS (
  INSERT INTO menu_addons(menu_item_id,group_name,name,price_cents)
  SELECT dish.id,a.* FROM dish CROSS JOIN (VALUES
    ('Boosters','Unsweetened Peanut Butter',4900),
    ('Boosters','Chocolate Whey Protein',8900)
  ) a
)
INSERT INTO menu_variants(menu_item_id,name,price_direct_cents,price_aggregator_cents,is_default)
SELECT dish.id,v.* FROM dish CROSS JOIN (VALUES
  ('Regular Milk',59900,59900,true),
  ('Oats Milk - China Pudding',63900,63900,false),
  ('Almond Milk - Chia Pudding',64900,64900,false),
  ('Oats Milk - Protein shake',65900,65900,false),
  ('Almond Milk- Protein Shake',66900,66900,false)
) v;

-- Catalogue 825476306
WITH dish AS (
  INSERT INTO menu_items(category_id,name,description,bundled_image,dietary_tags,is_veg)
  SELECT id,'Orchard Fruit & Nut Overnight Oats','No added sugar. Creamy oats soaked overnight in honey and milk and crowned with fresh seasonal fruits and a troweled nut medley.

300g
serves 1','/dishes/orchard-fruit-nut-overnight-oats.webp',ARRAY['Veg'],true
  FROM menu_categories WHERE name='Overnight Delight'
  RETURNING id
), extras AS (
  INSERT INTO menu_addons(menu_item_id,group_name,name,price_cents)
  SELECT dish.id,a.* FROM dish CROSS JOIN (VALUES
    ('Boosters','Unsweetened Peanut Butter',4900),
    ('Boosters','Chocolate Whey Protein',8900)
  ) a
)
INSERT INTO menu_variants(menu_item_id,name,price_direct_cents,price_aggregator_cents,is_default)
SELECT dish.id,v.* FROM dish CROSS JOIN (VALUES
  ('Regular Milk',27900,27900,true),
  ('Oats Milk',31900,31900,false),
  ('Almond Milk',32900,32900,false)
) v;

-- Catalogue 825476307
WITH dish AS (
  INSERT INTO menu_items(category_id,name,description,bundled_image,dietary_tags,is_veg)
  SELECT id,'Peanut Butter & Banana Bliss Oats','No added sugar. Velvety overnight oats sweetened with honey, swirled with rich peanut butter and topped with fresh seasonal fruits.

300g
serves 1','/dishes/peanut-butter-banana-bliss-oats.webp',ARRAY['Veg'],true
  FROM menu_categories WHERE name='Overnight Delight'
  RETURNING id
), extras AS (
  INSERT INTO menu_addons(menu_item_id,group_name,name,price_cents)
  SELECT dish.id,a.* FROM dish CROSS JOIN (VALUES
    ('Boosters','Unsweetened Peanut Butter',4900),
    ('Boosters','Chocolate Whey Protein',8900)
  ) a
)
INSERT INTO menu_variants(menu_item_id,name,price_direct_cents,price_aggregator_cents,is_default)
SELECT dish.id,v.* FROM dish CROSS JOIN (VALUES
  ('Regular Milk',32900,32900,true),
  ('Oats Milk',36900,36900,false),
  ('Almond Milk',37900,37900,false)
) v;

-- Catalogue 825476308
WITH dish AS (
  INSERT INTO menu_items(category_id,name,description,bundled_image,dietary_tags,is_veg)
  SELECT id,'Dark Cocoa & Crunch Overnight Oats','No added sugar. Rich chocolate infused oats layered with fresh seasonal fruits and a generous handful of crisp artisan granola, sweetened with honey.

300g
serves 1','/dishes/dark-cocoa-crunch-overnight-oats.webp',ARRAY['Veg'],true
  FROM menu_categories WHERE name='Overnight Delight'
  RETURNING id
), extras AS (
  INSERT INTO menu_addons(menu_item_id,group_name,name,price_cents)
  SELECT dish.id,a.* FROM dish CROSS JOIN (VALUES
    ('Boosters','Unsweetened Peanut Butter',4900),
    ('Boosters','Chocolate Whey Protein',8900)
  ) a
)
INSERT INTO menu_variants(menu_item_id,name,price_direct_cents,price_aggregator_cents,is_default)
SELECT dish.id,v.* FROM dish CROSS JOIN (VALUES
  ('Regular Milk',32900,32900,true),
  ('Oats Milk',36900,36900,false),
  ('Almond Milk',37900,37900,false)
) v;

-- Catalogue 825476312
WITH dish AS (
  INSERT INTO menu_items(category_id,name,description,bundled_image,dietary_tags,is_veg)
  SELECT id,'Classic Fruit & Nut Chia Pudding','No added sugar. Omega packed chia pudding topped with crisp seasonal fruits and roasted nuts for the ultimate crunch, sweetened with honey.

300g
serves 1','/dishes/classic-fruit-nut-chia-pudding.webp',ARRAY['Veg'],true
  FROM menu_categories WHERE name='Overnight Delight'
  RETURNING id
), extras AS (
  INSERT INTO menu_addons(menu_item_id,group_name,name,price_cents)
  SELECT dish.id,a.* FROM dish CROSS JOIN (VALUES
    ('Boosters','Unsweetened Peanut Butter',4900),
    ('Boosters','Chocolate Whey Protein',8900)
  ) a
)
INSERT INTO menu_variants(menu_item_id,name,price_direct_cents,price_aggregator_cents,is_default)
SELECT dish.id,v.* FROM dish CROSS JOIN (VALUES
  ('Regular Milk',29900,29900,true),
  ('Oats Milk',33900,33900,false),
  ('Almond Milk',34900,34900,false)
) v;

-- Catalogue 825476313
WITH dish AS (
  INSERT INTO menu_items(category_id,name,description,bundled_image,dietary_tags,is_veg)
  SELECT id,'Double Dutch Chocolate Chia Pudding','No added sugar. Indulgent thick cocoa chia pudding that eats like dessert with fresh fruits and toasted nuts. Sweetened with honey.

300g
serves 1','/dishes/double-dutch-chocolate-chia-pudding.webp',ARRAY['Veg'],true
  FROM menu_categories WHERE name='Overnight Delight'
  RETURNING id
), extras AS (
  INSERT INTO menu_addons(menu_item_id,group_name,name,price_cents)
  SELECT dish.id,a.* FROM dish CROSS JOIN (VALUES
    ('Boosters','Unsweetened Peanut Butter',4900),
    ('Boosters','Chocolate Whey Protein',8900)
  ) a
)
INSERT INTO menu_variants(menu_item_id,name,price_direct_cents,price_aggregator_cents,is_default)
SELECT dish.id,v.* FROM dish CROSS JOIN (VALUES
  ('Regular Milk',35900,35900,true),
  ('Oats Milk',39900,39900,false),
  ('Almond Milk',40900,40900,false)
) v;

-- Catalogue 826925299
WITH dish AS (
  INSERT INTO menu_items(category_id,name,description,bundled_image,dietary_tags,is_veg)
  SELECT id,'Mixed Fruit Bowl','A refreshing medley of freshly cut seasonal fruits. Naturally sweet, colourful and full of fruity goodness, making it a light and refreshing snack for any time of the day.','/dishes/mixed-fruit-bowl.webp',ARRAY['Veg'],true
  FROM menu_categories WHERE name='Fruit Bowl'
  RETURNING id
)
INSERT INTO menu_variants(menu_item_id,name,price_direct_cents,price_aggregator_cents,is_default)
SELECT dish.id,v.* FROM dish CROSS JOIN (VALUES
  ('Mixed Fruit Bowl',20900,20900,true)
) v;

-- Catalogue 828040673
WITH dish AS (
  INSERT INTO menu_items(category_id,name,description,bundled_image,dietary_tags,is_veg)
  SELECT id,'Guava Crunch Bowl','Freshly chopped guava with a naturally sweet flavor, sprinkled with chilli and refreshing crunch. Packed with dietary fiber and vitamin C, this wholesome fruit bowl makes a light and nutritious anytime snack. No added sugar.','/dishes/guava-crunch-bowl.webp',ARRAY['Veg'],true
  FROM menu_categories WHERE name='Fruit Bowl'
  RETURNING id
)
INSERT INTO menu_variants(menu_item_id,name,price_direct_cents,price_aggregator_cents,is_default)
SELECT dish.id,v.* FROM dish CROSS JOIN (VALUES
  ('Guava Crunch Bowl',18900,18900,true)
) v;

-- Catalogue 828040782
WITH dish AS (
  INSERT INTO menu_items(category_id,name,description,bundled_image,dietary_tags,is_veg)
  SELECT id,'Banana Bliss Bowl','Freshly sliced ripe bananas topped with a nutritious mix of chia, flax, pumpkin and sunflower seeds. Naturally sweet and delightfully crunchy, packed with dietary fiber, potassium and healthy fats. A wholesome anytime snack or post-workout energy boost with no added sugar.','/dishes/banana-bliss-bowl.webp',ARRAY['Veg'],true
  FROM menu_categories WHERE name='Fruit Bowl'
  RETURNING id
)
INSERT INTO menu_variants(menu_item_id,name,price_direct_cents,price_aggregator_cents,is_default)
SELECT dish.id,v.* FROM dish CROSS JOIN (VALUES
  ('Banana Bliss Bowl',15900,15900,true)
) v;

-- Catalogue 828041169
WITH dish AS (
  INSERT INTO menu_items(category_id,name,description,bundled_image,dietary_tags,is_veg)
  SELECT id,'Papaya & Superseed Bowl','Freshly diced, juicy ripe papaya topped with a nutritious blend of chia, flax, pumpkin and sunflower seeds. Naturally sweet with a delightful crunch, packed with dietary fiber, vitamins and healthy fats. A light, refreshing and wholesome anytime snack with no added sugar.','/dishes/papaya-superseed-bowl.webp',ARRAY['Veg'],true
  FROM menu_categories WHERE name='Fruit Bowl'
  RETURNING id
)
INSERT INTO menu_variants(menu_item_id,name,price_direct_cents,price_aggregator_cents,is_default)
SELECT dish.id,v.* FROM dish CROSS JOIN (VALUES
  ('Papaya & Superseed Bowl',18900,18900,true)
) v;

-- Catalogue 828041336
WITH dish AS (
  INSERT INTO menu_items(category_id,name,description,bundled_image,dietary_tags,is_veg)
  SELECT id,'Triple Egg White Protein Omelette','A light and fluffy omelette made with three fresh egg whites, delicately seasoned with salt and black pepper. Cooked to golden perfection, this protein-rich, low-carb omelette is ideal for a healthy breakfast or post-workout meal.','/dishes/triple-egg-white-protein-omelette.webp',ARRAY['Egg'],false
  FROM menu_categories WHERE name='Healthy Omelettes'
  RETURNING id
), extras AS (
  INSERT INTO menu_addons(menu_item_id,group_name,name,price_cents)
  SELECT dish.id,a.* FROM dish CROSS JOIN (VALUES
    ('Protein Power-Up','Extra Egg - 50g',3900),
    ('Protein Power-Up','Extra Paneer - 50g',6900),
    ('Protein Power-Up','Extra Chicken - 50g',7900)
  ) a
)
INSERT INTO menu_variants(menu_item_id,name,price_direct_cents,price_aggregator_cents,is_default)
SELECT dish.id,v.* FROM dish CROSS JOIN (VALUES
  ('Triple Egg White Protein Omelette',9900,9900,true)
) v;

-- Catalogue 828041730
WITH dish AS (
  INSERT INTO menu_items(category_id,name,description,bundled_image,dietary_tags,is_veg)
  SELECT id,'Double Egg Masala Omelette','A fluffy, flavorful omelette made with two whole eggs, freshly chopped onions, juicy tomatoes and aromatic Indian spices. Lightly pan-cooked to golden perfection, making it a delicious, protein-rich breakfast or anytime snack.','/dishes/double-egg-masala-omelette.webp',ARRAY['Egg'],false
  FROM menu_categories WHERE name='Healthy Omelettes'
  RETURNING id
), extras AS (
  INSERT INTO menu_addons(menu_item_id,group_name,name,price_cents)
  SELECT dish.id,a.* FROM dish CROSS JOIN (VALUES
    ('Protein Power-Up','Extra Egg - 50g',3900),
    ('Protein Power-Up','Extra Paneer - 50g',6900),
    ('Protein Power-Up','Extra Chicken - 50g',7900)
  ) a
)
INSERT INTO menu_variants(menu_item_id,name,price_direct_cents,price_aggregator_cents,is_default)
SELECT dish.id,v.* FROM dish CROSS JOIN (VALUES
  ('Double Egg Masala Omelette',9900,9900,true)
) v;

-- Catalogue 828041731
WITH dish AS (
  INSERT INTO menu_items(category_id,name,description,bundled_image,dietary_tags,is_veg)
  SELECT id,'Cheesy Double Egg Omelette','A fluffy omelette made with two fresh whole eggs, melted cheese and a touch of aromatic spices. Lightly pan-cooked to golden perfection, delivering a creamy, cheesy and protein-rich breakfast.','/dishes/cheesy-double-egg-omelette.webp',ARRAY['Egg'],false
  FROM menu_categories WHERE name='Healthy Omelettes'
  RETURNING id
), extras AS (
  INSERT INTO menu_addons(menu_item_id,group_name,name,price_cents)
  SELECT dish.id,a.* FROM dish CROSS JOIN (VALUES
    ('Protein Power-Up','Extra Egg - 50g',3900),
    ('Protein Power-Up','Extra Paneer - 50g',6900),
    ('Protein Power-Up','Extra Chicken - 50g',7900)
  ) a
)
INSERT INTO menu_variants(menu_item_id,name,price_direct_cents,price_aggregator_cents,is_default)
SELECT dish.id,v.* FROM dish CROSS JOIN (VALUES
  ('Cheesy Double Egg Omelette',14900,14900,true)
) v;

-- Catalogue 826904927
WITH dish AS (
  INSERT INTO menu_items(category_id,name,description,bundled_image,dietary_tags,is_veg)
  SELECT id,'Creamy Garden Egg Bowl','(350 g, Serves 1) Perfectly boiled eggs served with fluffy sweet corn basmati rice and colourful vegetables tossed in a rich, creamy cheese sauce. Prepared with milk, butter and a touch of seasoning for a wholesome, satisfying meal.','/dishes/creamy-garden-egg-bowl.webp',ARRAY['Egg'],false
  FROM menu_categories WHERE name='Rice Bowls'
  RETURNING id
), extras AS (
  INSERT INTO menu_addons(menu_item_id,group_name,name,price_cents)
  SELECT dish.id,a.* FROM dish CROSS JOIN (VALUES
    ('Protein Power-Up','Extra Egg - 50g',3900),
    ('Protein Power-Up','Extra Paneer - 50g',6900),
    ('Protein Power-Up','Extra Chicken - 50g',7900)
  ) a
)
INSERT INTO menu_variants(menu_item_id,name,price_direct_cents,price_aggregator_cents,is_default)
SELECT dish.id,v.* FROM dish CROSS JOIN (VALUES
  ('Creamy Garden Egg Bowl',35900,35900,true)
) v;

-- Catalogue 826904958
WITH dish AS (
  INSERT INTO menu_items(category_id,name,description,bundled_image,dietary_tags,is_veg)
  SELECT id,'Creamy Garden Paneer Bowl','Soft, golden-seared paneer cubes served with fluffy sweet corn basmati rice and colorful vegetables tossed in a smooth, creamy cheese sauce. A wholesome vegetarian meal with a delicious balance of protein, flavor and comfort.

350g
serves 1','/dishes/creamy-garden-paneer-bowl.webp',ARRAY['Veg'],true
  FROM menu_categories WHERE name='Rice Bowls'
  RETURNING id
), extras AS (
  INSERT INTO menu_addons(menu_item_id,group_name,name,price_cents)
  SELECT dish.id,a.* FROM dish CROSS JOIN (VALUES
    ('Protein Power-Up','Extra Egg - 50g',3900),
    ('Protein Power-Up','Extra Paneer - 50g',6900),
    ('Protein Power-Up','Extra Chicken - 50g',7900)
  ) a
)
INSERT INTO menu_variants(menu_item_id,name,price_direct_cents,price_aggregator_cents,is_default)
SELECT dish.id,v.* FROM dish CROSS JOIN (VALUES
  ('Creamy Garden Paneer Bowl',39900,39900,true)
) v;

-- Catalogue 826904961
WITH dish AS (
  INSERT INTO menu_items(category_id,name,description,bundled_image,dietary_tags,is_veg)
  SELECT id,'Creamy Garden Chicken Bowl','(350 g, Serves 1) Tender, seasoned chicken breast served with fluffy sweet corn basmati rice and colourful vegetables in a rich, creamy cheese sauce. A satisfying, protein-rich meal made with milk, butter and a touch of seasoning.','/dishes/creamy-garden-chicken-bowl.webp',ARRAY['Non-Veg'],false
  FROM menu_categories WHERE name='Rice Bowls'
  RETURNING id
), extras AS (
  INSERT INTO menu_addons(menu_item_id,group_name,name,price_cents)
  SELECT dish.id,a.* FROM dish CROSS JOIN (VALUES
    ('Protein Power-Up','Extra Egg - 50g',3900),
    ('Protein Power-Up','Extra Paneer - 50g',6900),
    ('Protein Power-Up','Extra Chicken - 50g',7900)
  ) a
)
INSERT INTO menu_variants(menu_item_id,name,price_direct_cents,price_aggregator_cents,is_default)
SELECT dish.id,v.* FROM dish CROSS JOIN (VALUES
  ('Creamy Garden Chicken Bowl',39900,39900,true)
) v;

-- Catalogue 825476309
WITH dish AS (
  INSERT INTO menu_items(category_id,name,description,bundled_image,dietary_tags,is_veg)
  SELECT id,'Spiced Paneer Macro Salad','Our high protein tender cubes of herb seasoned paneer over a bed of crisp greens, fresh cut vegetables and boiled beans.

350g
serves 1','/dishes/spiced-paneer-macro-salad.webp',ARRAY['Veg','high_protein'],true
  FROM menu_categories WHERE name='Salads'
  RETURNING id
), extras AS (
  INSERT INTO menu_addons(menu_item_id,group_name,name,price_cents)
  SELECT dish.id,a.* FROM dish CROSS JOIN (VALUES
    ('Protein Power-Up','Extra Egg - 50g',3900),
    ('Protein Power-Up','Extra Paneer - 50g',6900),
    ('Protein Power-Up','Extra Chicken - 50g',7900)
  ) a
)
INSERT INTO menu_variants(menu_item_id,name,price_direct_cents,price_aggregator_cents,is_default)
SELECT dish.id,v.* FROM dish CROSS JOIN (VALUES
  ('Spiced Paneer Macro Salad',35900,35900,true)
) v;

-- Catalogue 825476310
WITH dish AS (
  INSERT INTO menu_items(category_id,name,description,bundled_image,dietary_tags,is_veg)
  SELECT id,'Farmhouse Egg Power Salad','Protein packed farm fresh eggs tossed with crisp garden greens, crunchy market veggies, and beans.

350g
serves 1','/dishes/farmhouse-egg-power-salad.webp',ARRAY['Egg'],false
  FROM menu_categories WHERE name='Salads'
  RETURNING id
), extras AS (
  INSERT INTO menu_addons(menu_item_id,group_name,name,price_cents)
  SELECT dish.id,a.* FROM dish CROSS JOIN (VALUES
    ('Protein Power-Up','Extra Egg - 50g',3900),
    ('Protein Power-Up','Extra Paneer - 50g',6900),
    ('Protein Power-Up','Extra Chicken - 50g',7900)
  ) a
)
INSERT INTO menu_variants(menu_item_id,name,price_direct_cents,price_aggregator_cents,is_default)
SELECT dish.id,v.* FROM dish CROSS JOIN (VALUES
  ('Farmhouse Egg Power Salad',27900,27900,true)
) v;

-- Catalogue 825476311
WITH dish AS (
  INSERT INTO menu_items(category_id,name,description,bundled_image,dietary_tags,is_veg)
  SELECT id,'Artisan Chicken Fuel Salad','Juicy, tender chicken breast served over crisp garden greens and vibrant veggies our highest protein savory heavyweight.

350g
serves 1','/dishes/artisan-chicken-fuel-salad.webp',ARRAY['Non-Veg'],false
  FROM menu_categories WHERE name='Salads'
  RETURNING id
), extras AS (
  INSERT INTO menu_addons(menu_item_id,group_name,name,price_cents)
  SELECT dish.id,a.* FROM dish CROSS JOIN (VALUES
    ('Protein Power-Up','Extra Egg - 50g',3900),
    ('Protein Power-Up','Extra Paneer - 50g',6900),
    ('Protein Power-Up','Extra Chicken - 50g',7900)
  ) a
)
INSERT INTO menu_variants(menu_item_id,name,price_direct_cents,price_aggregator_cents,is_default)
SELECT dish.id,v.* FROM dish CROSS JOIN (VALUES
  ('Artisan Chicken Fuel Salad',35900,35900,true)
) v;

-- Catalogue 826320399
WITH dish AS (
  INSERT INTO menu_items(category_id,name,description,bundled_image,dietary_tags,is_veg)
  SELECT id,'Desi Kaala Power Chana Chaat','A protein-packed mix of wholesome brown chickpeas, fresh onions, tomatoes, coriander and zesty lemon.

300g
serves 1','/dishes/desi-kaala-power-chana-chaat.webp',ARRAY['Veg'],true
  FROM menu_categories WHERE name='Healthy Chaats'
  RETURNING id
)
INSERT INTO menu_variants(menu_item_id,name,price_direct_cents,price_aggregator_cents,is_default)
SELECT dish.id,v.* FROM dish CROSS JOIN (VALUES
  ('Desi Kaala Power Chana Chaat',18900,18900,true)
) v;

-- Catalogue 826320400
WITH dish AS (
  INSERT INTO menu_items(category_id,name,description,bundled_image,dietary_tags,is_veg)
  SELECT id,'Classic Chana Fiesta','A refreshing blend of tender white chickpeas, crunchy onions, juicy tomatoes and tangy spices.

300g
serves 1','/dishes/classic-chana-fiesta.webp',ARRAY['Veg'],true
  FROM menu_categories WHERE name='Healthy Chaats'
  RETURNING id
)
INSERT INTO menu_variants(menu_item_id,name,price_direct_cents,price_aggregator_cents,is_default)
SELECT dish.id,v.* FROM dish CROSS JOIN (VALUES
  ('Classic Chana Fiesta',19900,19900,true)
) v;

-- Catalogue 826320401
WITH dish AS (
  INSERT INTO menu_items(category_id,name,description,bundled_image,dietary_tags,is_veg)
  SELECT id,'Zesty Corn Fiesta','A refreshing bowl of juicy sweet corn tossed with crunchy onions, fresh tomatoes, cucumber and a dash of lemon, pepper and salt. A perfect balance of sweet, tangy and crunchy goodness!

250g
serves 1','/dishes/zesty-corn-fiesta.webp',ARRAY['Veg'],true
  FROM menu_categories WHERE name='Healthy Chaats'
  RETURNING id
)
INSERT INTO menu_variants(menu_item_id,name,price_direct_cents,price_aggregator_cents,is_default)
SELECT dish.id,v.* FROM dish CROSS JOIN (VALUES
  ('Zesty Corn Fiesta',22900,22900,true)
) v;

-- Catalogue 827369906
WITH dish AS (
  INSERT INTO menu_items(category_id,name,description,bundled_image,dietary_tags,is_veg)
  SELECT id,'Sweet Potato Chaat','Wholesome boiled sweet potato cubes tossed in zesty house spices with crisp onions and juicy tomatoes, finished with a tangy tamarind and date chutney drizzle, cooling curd, and fresh pomegranate jewels. Zero oil, naturally sweet, high in fiber, and all the chaat satisfaction without the post-snack food coma. (250g serving)','/dishes/sweet-potato-chaat.webp',ARRAY['Veg'],true
  FROM menu_categories WHERE name='Healthy Chaats'
  RETURNING id
)
INSERT INTO menu_variants(menu_item_id,name,price_direct_cents,price_aggregator_cents,is_default)
SELECT dish.id,v.* FROM dish CROSS JOIN (VALUES
  ('Sweet Potato Chaat',22900,22900,true)
) v;

-- Catalogue 826263526
WITH dish AS (
  INSERT INTO menu_items(category_id,name,description,bundled_image,dietary_tags,is_veg)
  SELECT id,'Buttermilk','Refreshing, creamy traditional buttermilk (Chaas), light and soothing with a deliciously tangy taste. Served chilled.

300 ml
serves 1','/dishes/buttermilk.webp',ARRAY['Veg'],true
  FROM menu_categories WHERE name='Juices and Drinks'
  RETURNING id
)
INSERT INTO menu_variants(menu_item_id,name,price_direct_cents,price_aggregator_cents,is_default)
SELECT dish.id,v.* FROM dish CROSS JOIN (VALUES
  ('Buttermilk',7900,7900,true)
) v;

-- Catalogue 827352145
WITH dish AS (
  INSERT INTO menu_items(category_id,name,description,bundled_image,dietary_tags,is_veg)
  SELECT id,'Healthy Abc Juice','A refreshing blend of fresh apples, earthy beetroot and sweet carrots, freshly prepared to deliver a naturally sweet flavor and vibrant color. A delicious, nutrient-rich drink to keep you refreshed and energized throughout the day.

300g
serves 1','/dishes/healthy-abc-juice.webp',ARRAY['Veg'],true
  FROM menu_categories WHERE name='Juices and Drinks'
  RETURNING id
)
INSERT INTO menu_variants(menu_item_id,name,price_direct_cents,price_aggregator_cents,is_default)
SELECT dish.id,v.* FROM dish CROSS JOIN (VALUES
  ('Healthy Abc Juice',15900,15900,true)
) v;

-- Catalogue 827369858
WITH dish AS (
  INSERT INTO menu_items(category_id,name,description,bundled_image,dietary_tags,is_veg)
  SELECT id,'Iced Lemon Tea','No added sugar. A refreshing blend of freshly brewed tea and zesty lemon, served chilled over ice. Light, crisp and perfectly refreshing, making it an ideal drink to beat the heat.

350ml
serves 1','/dishes/iced-lemon-tea.webp',ARRAY['Veg'],true
  FROM menu_categories WHERE name='Juices and Drinks'
  RETURNING id
)
INSERT INTO menu_variants(menu_item_id,name,price_direct_cents,price_aggregator_cents,is_default)
SELECT dish.id,v.* FROM dish CROSS JOIN (VALUES
  ('Iced Lemon Tea',18900,18900,true)
) v;

-- Catalogue 831667248
WITH dish AS (
  INSERT INTO menu_items(category_id,name,description,bundled_image,dietary_tags,is_veg)
  SELECT id,'Iced Honey Lemonade','No refined sugar. Freshly squeezed lemon juice, naturally sweetened with honey and served over ice. A refreshing balance of sweetness and tanginess.

350Ml per serving','/dishes/iced-honey-lemonade.webp',ARRAY['Veg'],true
  FROM menu_categories WHERE name='Juices and Drinks'
  RETURNING id
)
INSERT INTO menu_variants(menu_item_id,name,price_direct_cents,price_aggregator_cents,is_default)
SELECT dish.id,v.* FROM dish CROSS JOIN (VALUES
  ('Iced Honey Lemonade',11900,11900,true)
) v;

-- Catalogue 826287395
WITH dish AS (
  INSERT INTO menu_items(category_id,name,description,bundled_image,dietary_tags,is_veg)
  SELECT id,'Dry fruits shake','No added sugar. A rich and creamy Dry Fruits Shake made with wholesome dates, raisins, almonds, cashews and fresh milk. Naturally sweet, deliciously nutty and packed with energy. A perfect refreshing treat!

250 ml
serves 1','/dishes/dry-fruits-shake.webp',ARRAY['Veg'],true
  FROM menu_categories WHERE name='Juices and Drinks'
  RETURNING id
)
INSERT INTO menu_variants(menu_item_id,name,price_direct_cents,price_aggregator_cents,is_default)
SELECT dish.id,v.* FROM dish CROSS JOIN (VALUES
  ('Dry fruits shake',27900,27900,true)
) v;

-- Catalogue 826264187
WITH dish AS (
  INSERT INTO menu_items(category_id,name,description,bundled_image,dietary_tags,is_veg)
  SELECT id,'Date Milkshake','No added sugar. A rich and creamy Dates Shake made with wholesome dates and fresh milk. Naturally sweet, deliciously packed with energy. A perfect refreshing treat!

250 ml
serves 1','/dishes/date-milkshake.webp',ARRAY['Veg'],true
  FROM menu_categories WHERE name='Juices and Drinks'
  RETURNING id
), extras AS (
  INSERT INTO menu_addons(menu_item_id,group_name,name,price_cents)
  SELECT dish.id,a.* FROM dish CROSS JOIN (VALUES
    ('Boosters','Unsweetened Peanut Butter',4900),
    ('Boosters','Chocolate Whey Protein',8900)
  ) a
)
INSERT INTO menu_variants(menu_item_id,name,price_direct_cents,price_aggregator_cents,is_default)
SELECT dish.id,v.* FROM dish CROSS JOIN (VALUES
  ('Date Milkshake',19900,19900,true)
) v;

-- Catalogue 827445896
WITH dish AS (
  INSERT INTO menu_items(category_id,name,description,bundled_image,dietary_tags,is_veg)
  SELECT id,'Choco-nana muscle Fuel','No added sugar. High protein, creamy and delicious shake made with ripe bananas, rich chocolate whey protein and milk. A satisfying blend of taste and nutrition, perfect for a post-workout boost or a protein-packed treat.

350Ml per serving.','/dishes/choco-nana-muscle-fuel.webp',ARRAY['Veg','high_protein'],true
  FROM menu_categories WHERE name='Juices and Drinks'
  RETURNING id
), extras AS (
  INSERT INTO menu_addons(menu_item_id,group_name,name,price_cents)
  SELECT dish.id,a.* FROM dish CROSS JOIN (VALUES
    ('Boosters','Unsweetened Peanut Butter',4900),
    ('Boosters','Chocolate Whey Protein',8900)
  ) a
)
INSERT INTO menu_variants(menu_item_id,name,price_direct_cents,price_aggregator_cents,is_default)
SELECT dish.id,v.* FROM dish CROSS JOIN (VALUES
  ('Choco-nana muscle Fuel',29900,29900,true)
) v;

-- Catalogue 831681443
WITH dish AS (
  INSERT INTO menu_items(category_id,name,description,bundled_image,dietary_tags,is_veg)
  SELECT id,'Oats Banana Smoothie','A creamy, filling blend of ripe bananas, wholesome oats, milk and chia seeds. Naturally sweet and deliciously smooth, perfect for breakfast or a satisfying midday snack.

350Ml per serving.','/dishes/oats-banana-smoothie.webp',ARRAY['Veg'],true
  FROM menu_categories WHERE name='Juices and Drinks'
  RETURNING id
), extras AS (
  INSERT INTO menu_addons(menu_item_id,group_name,name,price_cents)
  SELECT dish.id,a.* FROM dish CROSS JOIN (VALUES
    ('Boosters','Unsweetened Peanut Butter',4900),
    ('Boosters','Chocolate Whey Protein',8900),
    ('Protein Power-Up','Extra Egg - 50g',3900),
    ('Protein Power-Up','Extra Paneer - 50g',6900),
    ('Protein Power-Up','Extra Chicken - 50g',7900)
  ) a
)
INSERT INTO menu_variants(menu_item_id,name,price_direct_cents,price_aggregator_cents,is_default)
SELECT dish.id,v.* FROM dish CROSS JOIN (VALUES
  ('Regular Milk',19900,19900,true),
  ('Oats Milk',13900,13900,false),
  ('Almond Milk',15900,15900,false)
) v;
