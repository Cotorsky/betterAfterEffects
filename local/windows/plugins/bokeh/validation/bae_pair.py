from bae_test import *
def run_stock():
    stock=base.parent/'backup-20261228/AE2027'
    assert sha(stock/'Bokeh.aex')=='f07b52f025c9500a1ea37b7d8568a9cae567b31bfa68a68e84475d1a062150b1'
    folders=os.pathsep.join(map(str,[stock,common,ae/'Plug-ins']))
    opts={'BAE_AEX_ONLY_PLUGIN_PATH':'1','BAE_AEX_PLUGIN_PATH':folders,'BAE_DISABLE_CUDA_BOKEH':'1'}
    render('bae-native-final',frames='8-13',options=opts)
if __name__=='__main__':
    run_stock()
    render('bae-auto-v6',frames='8-13')
