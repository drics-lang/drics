"""Shared test data: small catalogs, customers and contexts built in code (no files)."""

from shop import checkout
from shop.model import Line, Order

CATALOG = """sku,name,category,price,weight_g,tax_class
KB-01,Keyboard,hardware,4999,900,std
MS-03,Mouse,hardware,2499,150,std
CB-02,USB cable,accessory,799,60,std
ST-05,Sticker pack,accessory,299,20,reduced
BK-07,Field guide,books,1850,400,books
"""

CUSTOMERS = """id,name,tier,region,exempt
ann,Ann Ames,gold,NY,no
ben,Ben Booth,silver,CA,no
cat,Cat Cole,basic,TX,no
fay,Fay Fox,silver,NY,yes
eve,Eve Ellis,gold,EU,no
"""

RATES = """region,tax_class,bps
NY,std,888
NY,reduced,400
NY,books,0
NY,ship,888
CA,std,725
TX,std,625
TX,ship,625
*,std,500
*,books,0
"""

ZONES = """region,zone,base,per_kg
NY,east,500,120
CA,west,650,150
*,intl,1500,400
"""

STOCK = """sku,units,reorder_at
KB-01,10,3
MS-03,5,5
CB-02,40,10
ST-05,100,20
BK-07,2,1
"""


def context(strict=False):
    return checkout.build_context(CATALOG, CUSTOMERS, RATES, ZONES, strict)


def order(oid, customer, items, codes=(), ship="standard"):
    lines = tuple(Line(sku, qty) for sku, qty in items)
    return Order(oid, customer, lines, tuple(codes), ship)
